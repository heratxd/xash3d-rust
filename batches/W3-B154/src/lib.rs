//! Порт `xash3d/mainui/controls/Field.cpp` (574 строки) + `Field.h` (78) —
//! однострочное поле ввода меню (`CMenuField`).
//!
//! Модель оригинала сохранена дословно:
//! - буфер — байтовый `char[UI_MAX_FIELD_LINE]` (256, NUL-терминация),
//!   курсор/scroll — байтовые индексы, вставка — `memmove` одного байта
//!   (мультибайтовые UTF-8 символы приходят по одному байту на `Char`-событие
//!   и собираются в буфере; ход курсора — через `UtfMoveLeft/Right`);
//! - overscroll-окно: `iScroll` пересчитывается через `CutText(reverse=true)`,
//!   `Draw` дополнительно гарантирует видимость курсора;
//! - правки (`KeyDown`/`Char`) при `handled`/`insert` всегда делают
//!   `SetCvarString(szBuffer)` + `_Event(QM_CHANGED)` (Editable-семантика);
//! - quirk'и C сохранены и помечены `QUIRK:` (ctrl-a/e вставляют управляющий
//!   байт, `VidInit` считает scroll со СТАРЫМ `iRealWidth`, в `K_RIGHTARROW`
//!   относительный `maxIdx` сравнивается с абсолютным курсором и т.д.).
//!
//! Engine-зависимости (`EngFuncs::*`, `g_FontMgr`, `uiStatic`, `gpGlobals`,
//! `UI_Draw*`, базовый `CMenuBaseItem`/`CMenuEditable`) вынесены в локальные
//! трейты [`FieldBackend`] / [`FieldRender`] и типы `Point`/`Size` — всё
//! помечено `dedup`: при интеграции заменить общими определениями крейта.
//! Готовая тестовая реализация окружения — [`FixedFontBackend`]
//! (фиксированная ширина символа, запись cvar/clipboard/key-state/draw-вызовов).

#![allow(non_camel_case_types, non_snake_case, dead_code, unused_assignments)]

use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Константы оригинала (dedup: Primitive.h / BaseMenu.h / EventSystem.h /
// keydefs.h / Utils.h — минимальные копии с теми же значениями).
// ---------------------------------------------------------------------------

/// `UI_MAX_FIELD_LINE` (Field.h).
pub const UI_MAX_FIELD_LINE: usize = 256;

/// `CS_SIZE` (Utils.h) — размер `m_szString`/`m_szOriginalString` в Editable.
pub const CS_SIZE: usize = 64;

/// `UI_PULSE_DIVISOR` (BaseMenu.h), `float`.
pub const UI_PULSE_DIVISOR: f32 = 75.0;

// QMF_* (Primitive.h, BIT(n)).
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_INACTIVE: u32 = 1 << 2;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_NOTIFY: u32 = 1 << 9;
pub const QMF_HASKEYBOARDFOCUS: u32 = 1 << 11;
/// Орфография оригинала — `QMF_DISABLESCAILING`.
pub const QMF_DISABLESCAILING: u32 = 1 << 13;

// ETextAlignment (Primitive.h).
pub const QM_CENTER: u32 = 0;
pub const QM_TOP: u32 = 1 << 0;
pub const QM_BOTTOM: u32 = 1 << 1;
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_RIGHT: u32 = 1 << 3;

// ETF_* (BaseMenu.h).
pub const ETF_FORCECOL: u32 = 1 << 0;
pub const ETF_SHADOW: u32 = 1 << 1;
pub const ETF_NOSIZELIMIT: u32 = 1 << 2;
pub const ETF_ADDITIVE: u32 = 1 << 3;

// menuEvent_e (EventSystem.h).
pub const QM_GOTFOCUS: i32 = 1;
pub const QM_LOSTFOCUS: i32 = 2;
pub const QM_RELEASED: i32 = 3;
pub const QM_CHANGED: i32 = 4;
pub const QM_PRESSED: i32 = 5;
pub const QM_IMRESIZED: i32 = 6;

// Коды клавиш (engine/keydefs.h).
pub const K_BACKSPACE: i32 = 127;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_SHIFT: i32 = 134;
pub const K_INS: i32 = 147;
pub const K_DEL: i32 = 148;
pub const K_HOME: i32 = 151;
pub const K_END: i32 = 152;
pub const K_KP_INS: i32 = 170;
pub const K_MOUSE1: i32 = 241;

/// `ELetterCase` (Primitive.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum LetterCase {
    #[default]
    NoLetterCase = 0, // QM_NOLETTERCASE
    Lowercase = 1,    // QM_LOWERCASE
    Uppercase = 2,    // QM_UPPERCASE
}

/// `EFocusAnimation` (Primitive.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum FocusAnimation {
    #[default]
    NoFocusAnimation = 0, // QM_NOFOCUSANIMATION
    HighlightIfFocus = 1, // QM_HIGHLIGHTIFFOCUS
    PulseIfFocus = 2,     // QM_PULSEIFFOCUS
}

/// `CMenuEditable::cvarType_e` (Editable.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum CvarType {
    #[default]
    String = 0, // CVAR_STRING
    Value = 1,  // CVAR_VALUE (Field им не пользуется — всегда STRING)
}

// ---------------------------------------------------------------------------
// dedup: минимальные копии Point/Size из Primitive.h.
// ---------------------------------------------------------------------------

// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Primitive.h):
// локальные `ZERO`/`new`/`scale_with` идентичны каноническим.
pub use xtypes::{Point, Size};

// ---------------------------------------------------------------------------
// dedup: свободные хелперы Utils.h / FontManager / console.c, нужные Field.
// ---------------------------------------------------------------------------

/// `UnpackRGB` (Utils.h, inline).
pub fn unpack_rgb(ul_rgb: u32) -> (i32, i32, i32) {
    (
        ((ul_rgb & 0xFF0000) >> 16) as i32,
        ((ul_rgb & 0xFF00) >> 8) as i32,
        (ul_rgb & 0xFF) as i32,
    )
}

/// `PackAlpha` (Utils.h, inline): `(ulRGB) | (ulAlpha << 24)` — без маски/
/// clamp'а альфы, как в C.
pub fn pack_alpha(ul_rgb: u32, ul_alpha: u32) -> u32 {
    ul_rgb | (ul_alpha << 24)
}

/// `IsColorString(p)` (Utils.h): `^` + цифра `0..=9`.
pub fn is_color_string(bytes: &[u8], pos: usize) -> bool {
    pos + 1 < bytes.len()
        && bytes[pos] == b'^'
        && bytes[pos + 1] != 0
        && bytes[pos + 1].is_ascii_digit()
}

/// C-строка как срез: до первого NUL.
fn cstr(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&b| b == 0) {
        Some(p) => &bytes[..p],
        None => bytes,
    }
}

/// `Q_strncpy(dst, src, size)` (crtlib): копирует C-строку src не более чем
/// `size-1` байт и всегда ставит NUL (при `size > 0`); хвост dst не трогает.
/// Отличие от C: `size`, больший длины dst, клампится к dst (в C — переполнение).
pub fn q_strncpy(dst: &mut [u8], src: &[u8], size: usize) -> usize {
    if dst.is_empty() || size == 0 {
        return 0;
    }
    let limit = size.min(dst.len());
    let src = cstr(src);
    let n = src.len().min(limit - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
    n
}

/// `atoi` (C): ведущие пробелы/знак/цифры, нет цифр -> 0. Переполнение в C —
/// UB; здесь насыщение до i32.
pub fn atoi(data: &str) -> i32 {
    let bytes = data.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let neg = i < bytes.len() && bytes[i] == b'-';
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        any = true;
        val = val.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -val } else { val };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Stateful-декодер `EngFuncs::UtfProcessChar` (`Con_UtfProcessCharForce`,
/// engine/client/console.c) без конвертации codepage (возвращается сам
/// unicode-codepoint; для потребителей Field ненулевость результата решает
/// всё). При `utf8 == false` повторяет `Con_UtfProcessChar`: байт как есть.
#[derive(Clone, Copy, Debug)]
pub struct UtfProcessor {
    utf8: bool,
    m: i32, // -1 = ждём lead-байт/ASCII, иначе сколько continuation ещё нужно (цель k==m)
    k: i32,
    uc: i32,
}

impl UtfProcessor {
    pub fn new(utf8: bool) -> Self {
        Self {
            utf8,
            m: -1,
            k: 0,
            uc: 0,
        }
    }

    /// Сброс как `UtfProcessChar(0)`.
    pub fn reset(&mut self) {
        self.m = -1;
        self.k = 0;
        self.uc = 0;
    }

    /// Один вызов `UtfProcessChar(in)`: ненулевой результат — завершён
    /// печатный символ (ASCII возвращается сразу).
    pub fn process(&mut self, inp: i32) -> i32 {
        if !self.utf8 {
            return inp;
        }
        if inp == 0 {
            self.reset();
            return 0;
        }
        if self.m == -1 {
            self.uc = 0;
            if inp >= 0xF8 {
                return 0;
            } else if inp >= 0xF0 {
                self.uc = inp & 0x07;
                self.m = 3;
            } else if inp >= 0xE0 {
                self.uc = inp & 0x0F;
                self.m = 2;
            } else if inp >= 0xC0 {
                self.uc = inp & 0x1F;
                self.m = 1;
            } else if inp <= 0x7F {
                return inp;
            }
            // continuation-байт (0x80..=0xBF) без lead: m остаётся -1
            self.k = 0;
            return 0;
        }
        if self.k <= self.m {
            self.uc <<= 6;
            self.uc += inp & 0x3F;
            self.k += 1;
        }
        if inp > 0xBF || self.m < 0 {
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
}

fn byte_at(bytes: &[u8], i: i32) -> i32 {
    if i >= 0 && (i as usize) < bytes.len() {
        bytes[i as usize] as i32
    } else {
        0
    }
}

/// `EngFuncs::UtfMoveLeft(str, pos)`: позиция предыдущего печатного символа.
/// Без UTF-8 — `pos - 1` (даже для pos=0, как в C).
pub fn utf_move_left(bytes: &[u8], pos: i32, utf8: bool) -> i32 {
    if !utf8 {
        return pos.wrapping_sub(1);
    }
    let mut proc = UtfProcessor::new(true);
    proc.reset();
    if pos == 1 {
        return 0;
    }
    let mut k = 0;
    let mut i = 0;
    while i < pos - 1 {
        if proc.process(byte_at(bytes, i)) != 0 {
            k = i + 1;
        }
        i += 1;
    }
    k
}

/// `EngFuncs::UtfMoveRight(str, pos, length)`: позиция после следующего
/// печатного символа. Без UTF-8 — `pos + 1`.
pub fn utf_move_right(bytes: &[u8], pos: i32, length: i32, utf8: bool) -> i32 {
    if !utf8 {
        return pos.wrapping_add(1);
    }
    let mut proc = UtfProcessor::new(true);
    proc.reset();
    let mut i = pos;
    while i <= length {
        if proc.process(byte_at(bytes, i)) != 0 {
            return i + 1;
        }
        i += 1;
    }
    pos + 1
}

/// `ColorStrlen` (Utils.cpp) — длина без цветовых кодов `^N`.
/// QUIRK оригинала сохранён: `p++` делается ДО `UtfProcessChar(*p)`, т.е.
/// проверяется следующий байт — первый символ строки не считается, последний
/// (NUL) сбрасывает декодер. Используется в Draw только для мёртвого `x`.
pub fn color_strlen(bytes: &[u8], utf8: bool) -> i32 {
    let s = cstr(bytes);
    let mut proc = UtfProcessor::new(utf8);
    proc.reset();
    let mut len = 0;
    let mut p: usize = 0;
    while p < s.len() {
        if is_color_string(s, p) {
            p += 2;
            continue;
        }
        p += 1;
        let b = if p < s.len() { s[p] as i32 } else { 0 };
        if proc.process(b) != 0 {
            len += 1;
        }
    }
    len
}

// ---------------------------------------------------------------------------
// Backend: шрифт (FontManager) + engine (EngFuncs) + глобалки uiStatic/
// gpGlobals + хуки базовых классов. Реализации движка здесь нет (stub).
// ---------------------------------------------------------------------------

/// Результат `CFontManager::CutText` (index/wide/remaining);
/// в C wide/remaining — опциональные out-параметры.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CutTextResult {
    pub index: i32,
    pub wide: i32,
    pub remaining: bool,
}

pub trait FieldBackend {
    /// Ширина символа `uch` (сумма ABC) в нативных единицах шрифта
    /// (`CBaseFont::GetCharABCWidths`).
    fn char_width(&mut self, uch: i32) -> i32;
    /// `font->GetTall()`. `<= 0` — backend не задал нативный tall: тогда
    /// масштабный множитель CutText/GetTextWideScaled считается 1 (stub).
    fn font_tall(&self) -> i32 {
        0
    }

    /// `g_FontMgr.CutText(font, text, height, visibleSize, reverse,
    /// stopAtWhitespace, &wide, &remaining)` — дефолтная реализация повторяет
    /// алгоритм FontManager.cpp (с учётом SCALE_FONTS-масштаба visibleSize;
    /// при height<=0 в C деление на ноль — здесь visibleSize без масштаба).
    fn cut_text(
        &mut self,
        text: &[u8],
        height: i32,
        visible_size: i32,
        reverse: bool,
        stop_at_whitespace: bool,
    ) -> CutTextResult {
        let s = cstr(text);
        if s.is_empty() || visible_size <= 0 {
            return CutTextResult::default();
        }
        let tall = self.font_tall();
        let visible = if tall > 0 && height > 0 {
            (visible_size as f32 / height as f32 * tall as f32) as i32
        } else {
            visible_size
        };
        let utf8 = self.utf8_enabled();
        let mut proc = UtfProcessor::new(utf8);
        proc.reset();
        let mut wide: i32 = 0;
        let mut white_space_pos: i32 = 0;
        let mut ch: i32 = 0;
        // forward pass
        loop {
            if ch as usize >= s.len() {
                break;
            }
            if is_color_string(s, ch as usize) {
                ch += 2;
                continue;
            }
            let uch = proc.process(s[ch as usize] as i32);
            let mut x = 0;
            if uch != 0 {
                if uch == b'\n' as i32 {
                    ch += 1;
                    break;
                }
                x = self.char_width(uch);
                if uch == b' ' as i32 {
                    white_space_pos = ch;
                }
            }
            if !reverse && wide + x >= visible {
                break;
            }
            ch += 1;
            wide += x;
        }
        proc.reset();
        if !reverse {
            let remaining = (ch as usize) < s.len();
            if stop_at_whitespace && white_space_pos != 0 {
                return CutTextResult {
                    index: white_space_pos,
                    wide,
                    remaining,
                };
            }
            return CutTextResult {
                index: ch,
                wide,
                remaining,
            };
        }
        if wide < visible {
            return CutTextResult {
                index: 0,
                wide,
                remaining: false,
            };
        }
        // reverse: убираем символы с начала, пока не влезет
        let mut ch2: i32 = 0;
        let mut white2: i32 = 0;
        let mut wide2 = wide;
        let mut proc2 = UtfProcessor::new(utf8);
        proc2.reset();
        while (ch2 as usize) < s.len() && wide2 > visible {
            if is_color_string(s, ch2 as usize) {
                ch2 += 2;
                continue;
            }
            let uch = proc2.process(s[ch2 as usize] as i32);
            if uch != 0 {
                wide2 -= self.char_width(uch);
                if uch == b' ' as i32 {
                    white2 = ch2;
                }
            }
            ch2 += 1;
        }
        if stop_at_whitespace && white2 != 0 {
            return CutTextResult {
                index: white2,
                wide: wide2,
                remaining: true,
            };
        }
        CutTextResult {
            index: ch2,
            wide: wide2,
            remaining: true,
        }
    }

    /// `g_FontMgr.GetTextWideScaled(font, text, height, size)` (`size` —
    /// лимит байт без цветовых кодов, `-1` = вся строка). Дефолт повторяет
    /// GetTextSize + масштаб `height / fontTall`.
    fn get_text_wide_scaled(&mut self, text: &[u8], height: i32, size: i32) -> i32 {
        let s = cstr(text);
        if s.is_empty() {
            return 0;
        }
        let utf8 = self.utf8_enabled();
        let mut proc = UtfProcessor::new(utf8);
        proc.reset();
        let (mut x, mut wide_max) = (0i32, 0i32);
        let (mut ch, mut i) = (0usize, 0i32);
        while ch < s.len() && (size < 0 || i < size) {
            if is_color_string(s, ch) {
                ch += 2;
                continue;
            }
            let uch = proc.process(s[ch] as i32);
            if uch != 0 {
                if uch == b'\n' as i32 && ch + 1 < s.len() {
                    x = 0;
                } else {
                    x += self.char_width(uch);
                    if x > wide_max {
                        wide_max = x;
                    }
                }
            }
            i += 1;
            ch += 1;
        }
        let tall = self.font_tall();
        if tall > 0 && height != 0 {
            (wide_max as f32 * (height as f32 / tall as f32)) as i32
        } else {
            wide_max
        }
    }

    /// `g_utf8` движка (`Con_UtfProcessChar` vs не-UTF8 режим).
    fn utf8_enabled(&self) -> bool {
        true
    }

    // --- EngFuncs: клавиши / overstrike / clipboard / cvar / text input ---
    /// `EngFuncs::KEY_IsDown(key)`.
    fn is_key_down(&mut self, key: i32) -> bool {
        let _ = key;
        false
    }
    /// `EngFuncs::KEY_GetOverstrike()`.
    fn get_overstrike(&mut self) -> bool {
        false
    }
    /// `EngFuncs::KEY_SetOverstrike(v)`.
    fn set_overstrike(&mut self, _v: bool) {}
    /// `EngFuncs::GetClipboardData()` — байты (C ждет char*, NUL-терминация
    /// в Paste через strlen).
    fn get_clipboard_data(&mut self) -> Option<Vec<u8>> {
        None
    }
    /// `EngFuncs::GetCvarString(name)`.
    fn get_cvar_string(&mut self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    /// `EngFuncs::CvarSetString(name, value)` (путь WriteCvar без колбэка).
    fn write_cvar_string(&mut self, _name: &str, _value: &[u8]) {}
    /// `UI_EnableTextInput(enable)` -> `EngFuncs::EnableTextInput`.
    fn enable_text_input(&mut self, _enable: bool) {}
    /// `UI_CursorInRect(x, y, w, h)` (границы включительно).
    fn cursor_in_rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) -> bool {
        false
    }
    /// `uiStatic.cursorX`.
    fn cursor_x(&self) -> i32 {
        0
    }

    // --- глобалки uiStatic/gpGlobals (dedup) ---
    /// Макрос `ScreenHeight` = `(float)gpGlobals->scrHeight`.
    fn screen_height(&self) -> f32 {
        0.0
    }
    /// `uiStatic.scaleX`.
    fn scale_x(&self) -> f32 {
        1.0
    }
    /// `uiStatic.scaleY`.
    fn scale_y(&self) -> f32 {
        1.0
    }
    /// Макрос `UI_OUTLINE_WIDTH` = `uiStatic.outlineWidth`.
    fn outline_width(&self) -> i32 {
        0
    }
    /// `uiStatic.realTime`.
    fn real_time(&self) -> i32 {
        0
    }

    // --- хуки базовых классов (dedup: CMenuBaseItem / CMenuEditable) ---
    /// `CMenuBaseItem::VidInit()` (CalcPosition/CalcSizes/цвета по умолчанию).
    fn base_vid_init(&mut self) {}
    /// `CMenuBaseItem::_Event(ev)` (dispatch onChanged/onGotFocus/...).
    fn base_event(&mut self, _ev: i32) {}
    /// `CMenuBaseItem::KeyValueData(key, data)` для чужих Field ключей
    /// (в C всегда возвращает true после своей handling-логики).
    fn base_key_value_data(&mut self, _key: &str, _data: &str) -> bool {
        true
    }
    /// `CMenuEditable::onCvarChange` — вызывается из SetCvarString.
    fn on_cvar_change(&mut self) {}
    /// `CMenuEditable::onCvarWrite`: true = колбэк обработал запись сам,
    /// движок не трогаем (в C `if (onCvarWrite) onCvarWrite(this) else ...`).
    fn on_cvar_write(&mut self) -> bool {
        false
    }
    /// `CMenuEditable::onCvarGet`: true = колбэк есть (в C тогда UpdateCvar
    /// не читает движок и haveUpdate=false).
    fn on_cvar_get(&mut self) -> bool {
        false
    }
    /// `Host_Error(msg)` — в C завершает процесс.
    fn host_error(&mut self, message: &str) -> ! {
        panic!("{}", message)
    }
}

/// Отрисовка (UI_Draw* / EngFuncs::Draw*). Отдельный трейт: текстовой логике
/// поля он не нужен, нужен только `draw`.
pub trait FieldRender {
    /// `UI_DrawString(font, x, y, w, h, str, col, charH, justify, flags)`.
    /// Текст — C-строка (до первого NUL).
    fn draw_string(
        &mut self,
        font: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: &[u8],
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    );
    /// `UI_DrawPic(pos, size, color, pic)`.
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str);
    /// `UI_FillRect(pos, size, color)`.
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32);
    /// `UI_DrawRectangle(pos, size, color)`.
    fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32);
    /// `EngFuncs::DrawSetTextColor(r, g, b)`.
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32);
    /// `EngFuncs::DrawConsoleString(x, y, str)`.
    fn draw_console_string(&mut self, x: i32, y: i32, text: &[u8]);
}

// ---------------------------------------------------------------------------
// CMenuField
// ---------------------------------------------------------------------------

/// `class CMenuField : public CMenuEditable` (Field.h/.cpp).
pub struct MenuField {
    // --- поля CMenuBaseItem (dedup; интегратор заполняет через свой BaseItem) ---
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub font: i32, // HFont handle
    pub char_size: i32,
    pub sc_pos: Point,
    pub sc_size: Size,
    pub sc_ch_size: i32,
    pub sz_name: String,
    pub sz_status_text: Option<String>,
    pub color_base: u32,
    pub color_focus: u32,
    pub e_text_alignment: u32,
    pub e_letter_case: LetterCase,
    pub e_focus_animation: FocusAnimation,
    /// Родитель есть и его `GetRenderPosition().y` (для QM_IMRESIZED);
    /// `None` = `m_pParent == NULL`.
    pub parent_render_y: Option<i32>,
    /// `IsAbsolutePositioned()` базового элемента.
    pub absolute_positioned: bool,
    /// `this == m_pParent->ItemAtCursor()` на момент Draw.
    pub is_item_at_cursor: bool,
    // цвета-глобалки uiColor*/uiInput* (dedup: выставляет интегратор)
    pub color_help: u32,
    pub color_white: u32,
    pub color_dk_grey: u32,
    pub input_bg_color: u32,
    pub input_fg_color: u32,

    // --- поля CMenuEditable (dedup) ---
    pub b_update_immediately: bool,
    cvar_name: Option<String>,
    cvar_type: CvarType,
    force_update: bool,
    cvar_string_buf: [u8; CS_SIZE],
    cvar_original_string_buf: [u8; CS_SIZE],

    // --- собственные публичные поля Field.h ---
    pub b_allow_colorstrings: bool,
    pub b_hide_input: bool,
    pub b_numbers_only: bool,
    pub sz_background: Option<String>,
    /// `iMaxLength` — включая завершающий NUL (usable len = iMaxLength-1).
    pub i_max_length: i32,

    // --- приватное состояние Field.h ---
    buffer: [u8; UI_MAX_FIELD_LINE],
    cursor: i32,
    scroll: i32,
    real_width: i32,
    /// QUIRK: в C `m_bOverrideOverstrike` конструктором НЕ инициализируется
    /// (мусор); здесь честный `false`, поле нигде в Field.cpp не выставляется
    /// (только закомментированный TODO) — ветка overstrike всегда активна.
    override_overstrike: bool,
}

impl Default for MenuField {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuField {
    /// `CMenuField::CMenuField()` + базовые дефолты CMenuBaseItem/CMenuEditable.
    pub fn new() -> Self {
        Self {
            i_flags: QMF_DROPSHADOW,
            pos: Point::ZERO,
            size: Size::new(200, 32), // SetSize(200, 32)
            font: 0,
            char_size: 0,
            sc_pos: Point::ZERO,
            sc_size: Size::ZERO,
            sc_ch_size: 0,
            sz_name: String::new(), // SetNameAndStatus("", NULL)
            sz_status_text: None,
            color_base: 0,
            color_focus: 0,
            e_text_alignment: QM_CENTER,
            e_letter_case: LetterCase::NoLetterCase,
            e_focus_animation: FocusAnimation::NoFocusAnimation,
            parent_render_y: None,
            absolute_positioned: false,
            is_item_at_cursor: false,
            color_help: 0,
            color_white: 0,
            color_dk_grey: 0,
            input_bg_color: 0,
            input_fg_color: 0,
            b_update_immediately: false,
            cvar_name: None,
            cvar_type: CvarType::String,
            force_update: false,
            cvar_string_buf: [0; CS_SIZE],
            cvar_original_string_buf: [0; CS_SIZE],
            b_allow_colorstrings: true,
            b_hide_input: false,
            b_numbers_only: false,
            sz_background: None,
            i_max_length: 0,
            buffer: [0; UI_MAX_FIELD_LINE],
            cursor: 0,
            scroll: 0,
            real_width: 0,
            override_overstrike: false,
        }
    }

    // --- базовые сеттеры CMenuBaseItem (минимум, dedup) ---
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }

    // --- геттеры приватного состояния ---
    pub fn buffer_bytes(&self) -> &[u8] {
        cstr(&self.buffer)
    }
    /// Буфер как строка (invalid UTF-8 -> replacement, как lossy-конверсия).
    pub fn buffer_str(&self) -> String {
        String::from_utf8_lossy(self.buffer_bytes()).into_owned()
    }
    pub fn cursor(&self) -> i32 {
        self.cursor
    }
    pub fn scroll(&self) -> i32 {
        self.scroll
    }
    pub fn real_width(&self) -> i32 {
        self.real_width
    }
    pub fn override_overstrike(&self) -> bool {
        self.override_overstrike
    }
    pub fn set_cursor(&mut self, v: i32) {
        self.cursor = v;
    }
    pub fn set_scroll(&mut self, v: i32) {
        self.scroll = v;
    }
    pub fn set_real_width(&mut self, v: i32) {
        self.real_width = v;
    }
    pub fn set_override_overstrike(&mut self, v: bool) {
        self.override_overstrike = v;
    }
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    pub fn cvar_string(&self) -> &[u8] {
        cstr(&self.cvar_string_buf)
    }
    pub fn cvar_original_string(&self) -> &[u8] {
        cstr(&self.cvar_original_string_buf)
    }

    /// `strlen(szBuffer)` по байтовому массиву.
    fn buf_len(&self) -> i32 {
        match self.buffer.iter().position(|&b| b == 0) {
            Some(p) => p as i32,
            None => UI_MAX_FIELD_LINE as i32,
        }
    }

    fn idx(v: i32) -> usize {
        v.clamp(0, UI_MAX_FIELD_LINE as i32) as usize
    }

    /// `memmove` внутри буфера (count — как в C-вызовах, с NUL).
    fn memmove_buf(&mut self, dst: i32, src: i32, count: i32) {
        if count <= 0 {
            return;
        }
        let (d, s, n) = (Self::idx(dst), Self::idx(src), count as usize);
        let n = n.min(UI_MAX_FIELD_LINE - s).min(UI_MAX_FIELD_LINE - d);
        if n > 0 && s + n <= UI_MAX_FIELD_LINE && d + n <= UI_MAX_FIELD_LINE {
            self.buffer.copy_within(s..s + n, d);
        }
    }

    /// `CutText(font, szBuffer, m_scChSize, iRealWidth, reverse=true).index`
    fn scroll_reverse<B: FieldBackend>(&self, backend: &mut B) -> i32 {
        backend
            .cut_text(&self.buffer, self.sc_ch_size, self.real_width, true, false)
            .index
    }

    // --- Field.h inline: SetBuffer / GetBuffer ---
    /// `SetBuffer(buffer)`: Q_strncpy(256), cursor в конец, scroll — reverse-cut
    /// по ТЕКУЩЕМУ iRealWidth.
    pub fn set_buffer<B: FieldBackend>(&mut self, backend: &mut B, buffer: &[u8]) {
        q_strncpy(&mut self.buffer, buffer, UI_MAX_FIELD_LINE);
        self.cursor = self.buf_len();
        self.scroll = self.scroll_reverse(backend);
    }

    /// `GetBuffer()` — C-строка буфера.
    pub fn get_buffer(&self) -> &[u8] {
        self.buffer_bytes()
    }

    // --- CMenuEditable (dedup, подмножество нужное Field) ---

    /// `CMenuField::LinkCvar(name)` -> `LinkCvar(name, CVAR_STRING)`.
    pub fn link_cvar<B: FieldBackend>(&mut self, backend: &mut B, name: &str) {
        self.cvar_name = Some(name.to_string());
        self.cvar_type = CvarType::String;
        self.force_update = true;
        self.update_cvar(backend);
        self.force_update = false;
    }

    /// `CMenuEditable::UpdateCvar()`: при наличии onCvarGet-колбэка движок не
    /// читается; иначе STRING: если force или original изменилась —
    /// SetOriginalString + haveUpdate; в конце при haveUpdate — UpdateEditable().
    pub fn update_cvar<B: FieldBackend>(&mut self, backend: &mut B) {
        let mut have_update = self.force_update;
        if backend.on_cvar_get() {
            have_update = false;
        } else if self.cvar_type == CvarType::String {
            if let Some(name) = self.cvar_name.clone() {
                // Движок в C гарантирует не-NULL; stub-None трактуем как "".
                let val = backend.get_cvar_string(&name).unwrap_or_default();
                if self.force_update || cstr(&self.cvar_original_string_buf) != val.as_slice() {
                    self.set_original_string(backend, &val);
                    have_update = true;
                }
            }
        }
        if have_update {
            self.update_editable(backend);
        }
    }

    /// `CMenuEditable::SetOriginalString(psz)`.
    pub fn set_original_string<B: FieldBackend>(&mut self, backend: &mut B, psz: &[u8]) {
        q_strncpy(&mut self.cvar_string_buf, psz, CS_SIZE);
        let cur: Vec<u8> = cstr(&self.cvar_string_buf).to_vec();
        q_strncpy(&mut self.cvar_original_string_buf, &cur, CS_SIZE);
        if CS_SIZE > 0 {
            self.cvar_original_string_buf[CS_SIZE - 1] = 0;
        }
        let orig: Vec<u8> = cstr(&self.cvar_original_string_buf).to_vec();
        self.set_cvar_string(backend, &orig);
    }

    /// `CMenuEditable::SetCvarString(string)`. QUIRK C: сравнение указателей
    /// `string != m_szString` — почти всегда true (разные массивы), т.е.
    /// копирование+колбэк на каждый вызов; здесь копируем всегда.
    /// Копия урезана CS_SIZE (63 символа + NUL) — как в оригинале.
    pub fn set_cvar_string<B: FieldBackend>(&mut self, backend: &mut B, string: &[u8]) {
        q_strncpy(&mut self.cvar_string_buf, string, CS_SIZE);
        backend.on_cvar_change();
        if self.b_update_immediately {
            self.write_cvar(backend);
        }
    }

    /// `CMenuEditable::WriteCvar()`.
    pub fn write_cvar<B: FieldBackend>(&mut self, backend: &mut B) {
        if backend.on_cvar_write() {
            return;
        }
        if let Some(name) = self.cvar_name.clone() {
            let val: Vec<u8> = self.cvar_string().to_vec();
            backend.write_cvar_string(&name, &val);
        }
    }

    // --- виртуальные методы Field.cpp ---

    /// `Init()`: `iMaxLength++`, вне (1, 256) -> 255.
    pub fn init(&mut self) {
        self.i_max_length = self.i_max_length.wrapping_add(1);
        if self.i_max_length <= 1 || self.i_max_length >= UI_MAX_FIELD_LINE as i32 {
            self.i_max_length = UI_MAX_FIELD_LINE as i32 - 1;
        }
    }

    /// `VidInit()`: база, затем cursor/scroll — QUIRK: scroll считается по
    /// СТАРОМУ `iRealWidth`, и только потом `iRealWidth` пересчитывается.
    pub fn vid_init<B: FieldBackend>(&mut self, backend: &mut B) {
        backend.base_vid_init();
        self.cursor = self.buf_len();
        self.scroll = self.scroll_reverse(backend);
        self.real_width = self
            .sc_size
            .w
            .wrapping_sub(backend.outline_width().wrapping_mul(2));
    }

    /// `_Event(ev)`: focus/resize-логика Field + всегда в конце
    /// `CMenuBaseItem::_Event(ev)` (backend.base_event).
    pub fn _event<B: FieldBackend>(&mut self, backend: &mut B, ev: i32) {
        match ev {
            QM_LOSTFOCUS => {
                backend.enable_text_input(false);
                self.vid_init(backend);
            }
            QM_GOTFOCUS => {
                backend.enable_text_input(true);
            }
            QM_IMRESIZED => {
                let original_y = if self.i_flags & QMF_DISABLESCAILING != 0 {
                    self.pos.y
                } else {
                    self.pos.scale_with(backend.scale_x(), backend.scale_y()).y
                };
                let original_y = match self.parent_render_y {
                    Some(py) if !self.absolute_positioned => original_y.wrapping_add(py),
                    _ => original_y,
                };
                // gpGlobals->scrHeight - 100 * uiStatic.scaleY (float)
                let limit = backend.screen_height() - 100.0 * backend.scale_y();
                if (original_y as f32) > limit {
                    self.sc_pos.y = limit as i32;
                } else {
                    self.vid_init(backend);
                }
            }
            _ => {}
        }
        backend.base_event(ev);
    }

    /// Алиас `_event` в snake_case.
    pub fn event<B: FieldBackend>(&mut self, backend: &mut B, ev: i32) {
        self._event(backend, ev)
    }

    /// `Paste()`: clipboard побайтно уходит в Char (insert/overstrike как надо).
    pub fn paste<B: FieldBackend>(&mut self, backend: &mut B) {
        if let Some(data) = backend.get_clipboard_data() {
            let s = cstr(&data).to_vec();
            for b in s {
                self.char_input(backend, b as i32);
            }
        }
    }

    /// `Clear()`: memset буфера, cursor/scroll = 0 (без cvar/event).
    pub fn clear(&mut self) {
        self.buffer = [0; UI_MAX_FIELD_LINE];
        self.cursor = 0;
        self.scroll = 0;
    }

    /// `KeyDown(key) -> bool handled`.
    pub fn key_down<B: FieldBackend>(&mut self, backend: &mut B, key: i32) -> bool {
        let mut handled = false;

        // clipboard paste: Shift+Ins / Shift+KP_Ins
        if (key == K_INS || key == K_KP_INS) && backend.is_key_down(K_SHIFT) {
            self.paste(backend);
            handled = true;
        } else {
            let len = self.buf_len();
            let utf8 = backend.utf8_enabled();
            match key {
                K_INS => {
                    let cur = backend.get_overstrike();
                    backend.set_overstrike(!cur);
                    handled = true;
                }
                K_LEFTARROW => {
                    if self.cursor > 0 {
                        self.cursor = utf_move_left(&self.buffer, self.cursor, utf8);
                    }
                    if self.cursor < self.scroll {
                        self.scroll = utf_move_left(&self.buffer, self.scroll, utf8);
                    }
                    handled = true;
                }
                K_RIGHTARROW => {
                    let from_scroll = self.scroll as usize;
                    let res = backend.cut_text(
                        &self.buffer[from_scroll.min(UI_MAX_FIELD_LINE)..],
                        self.sc_ch_size,
                        self.real_width,
                        false,
                        false,
                    );
                    let max_idx = res.index;
                    let remaining = res.remaining;
                    if self.cursor < len {
                        self.cursor = utf_move_right(&self.buffer, self.cursor, len, utf8);
                    }
                    // QUIRK: maxIdx относителен buf+iScroll, сравнивается с
                    // абсолютным iCursor — как в C.
                    if remaining && self.cursor > max_idx {
                        self.scroll = utf_move_right(&self.buffer, self.scroll, len, utf8);
                    }
                    handled = true;
                }
                K_HOME => {
                    self.cursor = 0;
                    self.scroll = 0;
                    handled = true;
                }
                K_END => {
                    self.cursor = len;
                    self.scroll = self.scroll_reverse(backend);
                    handled = true;
                }
                K_BACKSPACE => {
                    if self.cursor > 0 {
                        let pos = utf_move_left(&self.buffer, self.cursor, utf8);
                        self.memmove_buf(pos, self.cursor, len - self.cursor + 1);
                        self.cursor = pos;
                        if self.scroll != 0 {
                            self.scroll = utf_move_left(&self.buffer, self.scroll, utf8);
                        }
                    }
                    handled = true;
                }
                K_DEL => {
                    if self.cursor < len {
                        let pos = utf_move_right(&self.buffer, self.cursor, len, utf8);
                        self.memmove_buf(self.cursor, pos, len - pos + 1);
                        self.scroll = self.scroll_reverse(backend);
                    }
                    handled = true;
                }
                K_MOUSE1 => {
                    // float y = m_scPos.y; кламп по ScreenHeight (size — без масштаба)
                    let mut y = self.sc_pos.y as f32;
                    let sh = backend.screen_height();
                    if y > sh - self.size.h as f32 - 40.0 {
                        y = sh - self.size.h as f32 - 15.0;
                    }
                    if backend.cursor_in_rect(self.sc_pos.x, y as i32, self.sc_size.w, self.sc_size.h) {
                        let mut w: i32 = 0;
                        let mut new_scroll = self.scroll;
                        let from_scroll = self.scroll as usize;
                        let res1 = backend.cut_text(
                            &self.buffer[from_scroll.min(UI_MAX_FIELD_LINE)..],
                            self.sc_ch_size,
                            self.real_width,
                            false,
                            false,
                        );
                        let mut i_width_in_chars = res1.index;
                        let mut remaining = res1.remaining;
                        w = res1.wide;
                        let x;
                        if self.e_text_alignment & QM_LEFT != 0 {
                            x = self.sc_pos.x;
                        } else if self.e_text_alignment & QM_RIGHT != 0 {
                            x = self.sc_pos.x + (self.sc_size.w - w);
                            if remaining {
                                if new_scroll > 0 {
                                    new_scroll -= 1;
                                }
                                if i_width_in_chars > 0 {
                                    i_width_in_chars -= 1;
                                }
                            }
                        } else {
                            x = self.sc_pos.x + (self.sc_size.w - w) / 2;
                        }
                        let from_new = new_scroll as usize;
                        let res2 = backend.cut_text(
                            &self.buffer[from_new.min(UI_MAX_FIELD_LINE)..],
                            self.sc_ch_size,
                            backend.cursor_x() - x,
                            false,
                            false,
                        );
                        let charpos = res2.index;
                        remaining = res2.remaining; // второй вызов перезаписывает remaining (QUIRK)
                        // QUIRK: + iScroll (старый), не newScroll
                        self.cursor = charpos + self.scroll;
                        if self.cursor > 0 {
                            self.cursor = utf_move_left(&self.buffer, self.cursor, utf8);
                            self.cursor = utf_move_right(&self.buffer, self.cursor, len, utf8);
                        }
                        if charpos == 0 && self.scroll != 0 {
                            self.scroll = utf_move_left(&self.buffer, self.scroll, utf8);
                        }
                        if charpos >= i_width_in_chars && remaining {
                            self.scroll = utf_move_right(&self.buffer, self.scroll, len, utf8);
                        }
                        if self.scroll > len {
                            self.scroll = len;
                        }
                        if self.cursor > len {
                            self.cursor = len;
                        }
                    }
                    handled = true;
                }
                _ => {}
            }
        }

        if handled {
            let buf: Vec<u8> = self.buffer_bytes().to_vec();
            self.set_cvar_string(backend, &buf);
            self._event(backend, QM_CHANGED);
        }
        handled
    }

    /// `Char(key)`: ввод одного байта/символа (см. quirk'и в начале файла).
    pub fn char_input<B: FieldBackend>(&mut self, backend: &mut B, mut key: i32) {
        let mut changed = false;

        if key == b'v' as i32 - b'a' as i32 + 1 {
            // ctrl-v is paste
            self.paste(backend);
            changed = true;
        } else if key == b'c' as i32 - b'a' as i32 + 1 {
            // ctrl-c clears the field
            self.clear();
            changed = true;
        }

        let len = self.buf_len();

        if key == b'a' as i32 - b'a' as i32 + 1 {
            // ctrl-a is home — QUIRK: дальше НЕ return, байт 0x01 вставится ниже
            self.cursor = 0;
            self.scroll = 0;
        } else if key == b'e' as i32 - b'a' as i32 + 1 {
            // ctrl-e is end — QUIRK: аналогично вставится байт 0x05
            self.cursor = len;
            self.scroll = self.scroll_reverse(backend);
        } else if key == b'^' as i32 && !self.b_allow_colorstrings {
            // ignore color key-symbol
            return;
        } else if self.b_numbers_only {
            if key < b'0' as i32 || key > b'9' as i32 {
                return;
            }
        } else if key < 32 {
            // non-printable (сюда попадают ctrl-v/ctrl-c выше — ранний выход
            // без финального SetCvarString/_Event на внешнем уровне)
            return;
        }

        match self.e_letter_case {
            LetterCase::Lowercase => {
                if (b'A' as i32..=b'Z' as i32).contains(&key) {
                    key += 32;
                }
            }
            LetterCase::Uppercase => {
                if (b'a' as i32..=b'z' as i32).contains(&key) {
                    key -= 32;
                }
            }
            LetterCase::NoLetterCase => {}
        }

        let byte = key as u8; // szBuffer[iCursor] = key (усечение до байта)
        let utf8 = backend.utf8_enabled();
        if backend.get_overstrike() && !self.override_overstrike {
            if self.cursor == self.i_max_length - 1 {
                return;
            }
            // X-байтный символ заменяется Y-байтным: сдвигаем хвост
            let pos = utf_move_right(&self.buffer, self.cursor, len, utf8);
            if pos != self.cursor + 1 {
                self.memmove_buf(self.cursor + 1, pos, len - pos + 1);
            }
            // (обратный случай Y > X — TODO в C, не реализован и здесь)
            let ci = Self::idx(self.cursor);
            if ci < UI_MAX_FIELD_LINE {
                self.buffer[ci] = byte;
            }
            self.cursor += 1;
            changed = true;
        } else {
            // insert mode
            if len == self.i_max_length - 1 {
                return; // all full
            }
            self.memmove_buf(self.cursor + 1, self.cursor, len + 1 - self.cursor);
            let ci = Self::idx(self.cursor);
            if ci < UI_MAX_FIELD_LINE {
                self.buffer[ci] = byte;
            }
            self.cursor += 1;
            changed = true;
        }

        if self.cursor > len {
            let ci = Self::idx(self.cursor);
            if ci < UI_MAX_FIELD_LINE {
                self.buffer[ci] = 0;
            }
            self.scroll = self.scroll_reverse(backend);
            changed = true;
        }

        let buf: Vec<u8> = self.buffer_bytes().to_vec();
        self.set_cvar_string(backend, &buf);
        self._event(backend, QM_CHANGED);
        let _ = changed; // в C флаг выставляется, но нигде не читается
    }

    /// `Draw()`: фон/рамка, имя, текст (маскировка при bHideInput),
    /// мигающий курсор при фокусе, highlight/pulse анимации.
    pub fn draw<B: FieldBackend + FieldRender>(&mut self, backend: &mut B) {
        let y = self.sc_pos.y as f32;
        let mut textflags: u32 = if self.i_flags & QMF_DROPSHADOW != 0 {
            ETF_SHADOW
        } else {
            0
        };
        let mut new_pos = self.sc_pos;

        textflags |= ETF_NOSIZELIMIT;

        if self.sz_status_text.is_some() && self.i_flags & QMF_NOTIFY != 0 {
            // int x = m_scPos.x + m_scSize.w + 16 * uiStatic.scaleX (float->int)
            let x = (self.sc_pos.x as f32 + self.sc_size.w as f32 + 16.0 * backend.scale_x()) as i32;
            let (r, g, b) = unpack_rgb(self.color_help);
            backend.draw_set_text_color(r, g, b);
            let st = self.sz_status_text.clone().unwrap();
            backend.draw_console_string(x, self.sc_pos.y, st.as_bytes());
        }

        let sh = backend.screen_height();
        if (new_pos.y as f32) > sh - self.sc_size.h as f32 - 40.0 {
            if self.i_flags & QMF_HASKEYBOARDFOCUS != 0 {
                new_pos.y = (sh - self.sc_size.h as f32 - 15.0) as i32;
            } else {
                return;
            }
        }

        let cursor_char: [u8; 1] = if backend.get_overstrike() {
            [11] // '\v'
        } else {
            [b'_']
        };

        let from_scroll = self.scroll as usize;
        let draw_len0 = backend
            .cut_text(
                &self.buffer[from_scroll.min(UI_MAX_FIELD_LINE)..],
                self.sc_ch_size,
                self.sc_size.w,
                false,
                false,
            )
            .index;
        let len = self.buf_len() + 1;

        // guarantee that cursor will be visible
        let prestep: i32;
        let mut draw_len = draw_len0;
        if len <= draw_len {
            prestep = 0;
        } else {
            if self.scroll + draw_len > len {
                self.scroll = len - draw_len;
                if self.scroll < 0 {
                    self.scroll = 0;
                }
            }
            prestep = self.scroll;
        }
        if prestep + draw_len > len {
            draw_len = len - prestep;
        }

        if draw_len >= UI_MAX_FIELD_LINE as i32 {
            backend.host_error("CMenuField::Draw: drawLen >= UI_MAX_FIELD_LINE\n");
        }

        // extract <drawLen> characters from the field at <prestep>
        let utf8 = backend.utf8_enabled();
        let text: Vec<u8> = if self.b_hide_input {
            let mut proc = UtfProcessor::new(utf8);
            proc.reset();
            let mut out: Vec<u8> = Vec::new();
            let start = prestep.max(0) as usize;
            for i in 0..draw_len.max(0) as usize {
                if start + i >= UI_MAX_FIELD_LINE {
                    break;
                }
                let byte = self.buffer[start + i];
                if proc.process(byte as i32) != 0 {
                    out.push(b'*');
                }
            }
            proc.reset();
            out
        } else {
            let start = prestep.max(0) as usize;
            let end = (start + draw_len.max(0) as usize).min(UI_MAX_FIELD_LINE);
            self.buffer[start..end].to_vec()
        };
        let text_c: &[u8] = cstr(&text);

        // find cursor position (начальный x в C мёртв: ниже при фокусе
        // пересчитывается, без фокуса не используется)
        let mut x0 = draw_len - (color_strlen(text_c, utf8) + 1);
        if x0 < 0 {
            x0 = 0;
        }
        let _ = x0;
        let mut cursor = self.cursor - prestep;
        if cursor < 0 {
            cursor = 0;
        }

        if let Some(bg) = self.sz_background.clone() {
            backend.draw_pic(new_pos, self.sc_size, self.color_white, &bg);
        } else {
            backend.fill_rect(new_pos, self.sc_size, self.input_bg_color);
            backend.draw_rectangle(new_pos, self.sc_size, self.input_fg_color);
        }

        let text_height = (y - (self.sc_ch_size as f32 * 1.5)) as i32;
        let name: Vec<u8> = self.sz_name.as_bytes().to_vec();
        backend.draw_string(
            self.font,
            self.sc_pos.x,
            text_height,
            self.sc_size.w,
            self.sc_ch_size,
            &name,
            self.color_help,
            self.sc_ch_size,
            QM_LEFT,
            textflags | ETF_FORCECOL,
        );

        if self.i_flags & QMF_GRAYED != 0 {
            backend.draw_string(
                self.font,
                new_pos.x,
                new_pos.y,
                self.sc_size.w,
                self.sc_size.h,
                text_c,
                self.color_dk_grey,
                self.sc_ch_size,
                self.e_text_alignment,
                textflags | ETF_FORCECOL,
            );
            return; // grayed
        }

        if !self.is_item_at_cursor {
            backend.draw_string(
                self.font,
                new_pos.x,
                new_pos.y,
                self.sc_size.w,
                self.sc_size.h,
                text_c,
                self.color_base,
                self.sc_ch_size,
                self.e_text_alignment,
                textflags,
            );
            return; // no focus
        }

        let wide = backend.get_text_wide_scaled(text_c, self.sc_ch_size, -1);
        let x = if self.e_text_alignment & QM_LEFT != 0 {
            new_pos.x
        } else if self.e_text_alignment & QM_RIGHT != 0 {
            new_pos.x + (self.sc_size.w - wide)
        } else {
            new_pos.x + (self.sc_size.w - wide) / 2
        };

        backend.draw_string(
            self.font,
            new_pos.x,
            new_pos.y,
            self.sc_size.w,
            self.sc_size.h,
            text_c,
            self.color_base,
            self.sc_ch_size,
            self.e_text_alignment,
            textflags,
        );

        let cursor_offset = if cursor != 0 {
            backend.get_text_wide_scaled(text_c, self.sc_ch_size, cursor)
        } else {
            0
        };
        let cursor_char_width = backend.get_text_wide_scaled(&cursor_char, self.sc_ch_size, -1);
        let blink = (backend.real_time() & 499) < 250;

        if blink {
            backend.draw_string(
                self.font,
                x + cursor_offset,
                y as i32,
                cursor_char_width,
                self.sc_size.h,
                &cursor_char,
                self.color_base,
                self.sc_ch_size,
                QM_LEFT,
                textflags | ETF_FORCECOL,
            );
        }

        match self.e_focus_animation {
            FocusAnimation::HighlightIfFocus => {
                backend.draw_string(
                    self.font,
                    new_pos.x,
                    new_pos.y,
                    self.sc_size.w,
                    self.sc_size.h,
                    text_c,
                    self.color_focus,
                    self.sc_ch_size,
                    self.e_text_alignment,
                    textflags,
                );
                if blink {
                    backend.draw_string(
                        self.font,
                        x + cursor_offset,
                        y as i32,
                        cursor_char_width,
                        self.sc_size.h,
                        &cursor_char,
                        self.color_focus,
                        self.sc_ch_size,
                        QM_LEFT,
                        textflags | ETF_FORCECOL,
                    );
                }
            }
            FocusAnimation::PulseIfFocus => {
                let alpha = (255.0f32
                    * (0.5 + 0.5 * (backend.real_time() as f32 / UI_PULSE_DIVISOR).sin()))
                    as u32;
                let color = pack_alpha(self.color_base, alpha);
                backend.draw_string(
                    self.font,
                    new_pos.x,
                    new_pos.y,
                    self.sc_size.w,
                    self.sc_size.h,
                    text_c,
                    color,
                    self.sc_ch_size,
                    self.e_text_alignment,
                    textflags,
                );
                if blink {
                    backend.draw_string(
                        self.font,
                        x + cursor_offset,
                        y as i32,
                        cursor_char_width,
                        self.sc_size.h,
                        &cursor_char,
                        color,
                        self.sc_ch_size,
                        QM_LEFT,
                        textflags | ETF_FORCECOL,
                    );
                }
            }
            FocusAnimation::NoFocusAnimation => {}
        }
    }

    /// `UpdateEditable()`: Q_strncpy(szBuffer, GetCvarString(name), iMaxLength).
    /// Курсор/scroll НЕ трогает (в отличие от SetBuffer).
    pub fn update_editable<B: FieldBackend>(&mut self, backend: &mut B) {
        if let Some(name) = self.cvar_name.clone() {
            if let Some(val) = backend.get_cvar_string(&name) {
                if self.i_max_length > 0 {
                    q_strncpy(&mut self.buffer, &val, self.i_max_length as usize);
                }
            }
        }
    }

    /// `KeyValueData(key, data)`: maxchars / NumericInputOnly / textHidden,
    /// иначе — базовый обработчик (backend hook, в C всегда true).
    pub fn key_value_data<B: FieldBackend>(&mut self, backend: &mut B, key: &str, data: &str) -> bool {
        match key {
            "maxchars" => {
                self.i_max_length = atoi(data);
            }
            "NumericInputOnly" => {
                self.b_numbers_only = atoi(data) != 0;
            }
            "textHidden" => {
                self.b_hide_input = atoi(data) != 0;
            }
            _ => return backend.base_key_value_data(key, data),
        }
        true
    }

    // --- C-имена как алиасы (совместимость с оригинальным API) ---
    pub fn Init(&mut self) {
        self.init()
    }
    pub fn VidInit<B: FieldBackend>(&mut self, backend: &mut B) {
        self.vid_init(backend)
    }
    pub fn KeyDown<B: FieldBackend>(&mut self, backend: &mut B, key: i32) -> bool {
        self.key_down(backend, key)
    }
    pub fn Char<B: FieldBackend>(&mut self, backend: &mut B, key: i32) {
        self.char_input(backend, key)
    }
    pub fn Draw<B: FieldBackend + FieldRender>(&mut self, backend: &mut B) {
        self.draw(backend)
    }
    pub fn Paste<B: FieldBackend>(&mut self, backend: &mut B) {
        self.paste(backend)
    }
    pub fn Clear(&mut self) {
        self.clear()
    }
    pub fn SetBuffer<B: FieldBackend>(&mut self, backend: &mut B, buffer: &[u8]) {
        self.set_buffer(backend, buffer)
    }
    pub fn UpdateEditable<B: FieldBackend>(&mut self, backend: &mut B) {
        self.update_editable(backend)
    }
    pub fn KeyValueData<B: FieldBackend>(&mut self, backend: &mut B, key: &str, data: &str) -> bool {
        self.key_value_data(backend, key, data)
    }
    pub fn LinkCvar<B: FieldBackend>(&mut self, backend: &mut B, name: &str) {
        self.link_cvar(backend, name)
    }
}

// ---------------------------------------------------------------------------
// FixedFontBackend: готовая stub-реализация окружения для тестов/интеграции.
// ---------------------------------------------------------------------------

/// Записанный вызов отрисовки (`FieldRender`).
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCall {
    SetTextColor(i32, i32, i32),
    ConsoleString(i32, i32, Vec<u8>),
    FillRect(Point, Size, u32),
    DrawRectangle(Point, Size, u32),
    DrawPic(Point, Size, u32, String),
    DrawString {
        font: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: Vec<u8>,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    },
}

/// Фиксированный моноширинный шрифт (`char_width` для любого символа) +
/// in-memory состояние движка. `cut_text`/`get_text_wide_scaled` — дефолтные
/// реализации трейта (алгоритм FontManager.cpp).
#[derive(Clone, Debug)]
pub struct FixedFontBackend {
    pub char_width: i32,
    pub tall: i32,
    pub utf8: bool,
    pub overstrike: bool,
    pub clipboard: Option<Vec<u8>>,
    pub cvars: HashMap<String, Vec<u8>>,
    pub keys_down: Vec<i32>,
    pub text_input_enabled: bool,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub screen_height: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub outline_width: i32,
    pub real_time: i32,
    pub written_cvars: Vec<(String, Vec<u8>)>,
    pub base_events: Vec<i32>,
    pub base_vid_init_calls: usize,
    pub base_key_value_calls: Vec<(String, String)>,
    pub cvar_changes: usize,
    pub cvar_write_hook_calls: usize,
    pub draw_calls: Vec<DrawCall>,
}

impl Default for FixedFontBackend {
    fn default() -> Self {
        Self::new(10)
    }
}

impl FixedFontBackend {
    pub fn new(char_width: i32) -> Self {
        Self {
            char_width,
            tall: 10,
            utf8: true,
            overstrike: false,
            clipboard: None,
            cvars: HashMap::new(),
            keys_down: Vec::new(),
            text_input_enabled: false,
            cursor_x: 0,
            cursor_y: 0,
            screen_height: 480.0,
            scale_x: 1.0,
            scale_y: 1.0,
            outline_width: 0,
            real_time: 0,
            written_cvars: Vec::new(),
            base_events: Vec::new(),
            base_vid_init_calls: 0,
            base_key_value_calls: Vec::new(),
            cvar_changes: 0,
            cvar_write_hook_calls: 0,
            draw_calls: Vec::new(),
        }
    }

    pub fn set_cvar(&mut self, name: &str, value: &[u8]) {
        self.cvars.insert(name.to_string(), value.to_vec());
    }
    pub fn press_key(&mut self, key: i32) {
        if !self.keys_down.contains(&key) {
            self.keys_down.push(key);
        }
    }
    pub fn release_key(&mut self, key: i32) {
        self.keys_down.retain(|&k| k != key);
    }
    /// Тексты всех DrawString-вызовов по порядку.
    pub fn draw_string_texts(&self) -> Vec<Vec<u8>> {
        self.draw_calls
            .iter()
            .filter_map(|c| match c {
                DrawCall::DrawString { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

impl FieldBackend for FixedFontBackend {
    fn char_width(&mut self, uch: i32) -> i32 {
        if uch == 0 {
            0
        } else {
            self.char_width
        }
    }
    fn font_tall(&self) -> i32 {
        self.tall
    }
    fn utf8_enabled(&self) -> bool {
        self.utf8
    }
    fn is_key_down(&mut self, key: i32) -> bool {
        self.keys_down.contains(&key)
    }
    fn get_overstrike(&mut self) -> bool {
        self.overstrike
    }
    fn set_overstrike(&mut self, v: bool) {
        self.overstrike = v;
    }
    fn get_clipboard_data(&mut self) -> Option<Vec<u8>> {
        self.clipboard.clone()
    }
    fn get_cvar_string(&mut self, name: &str) -> Option<Vec<u8>> {
        self.cvars.get(name).cloned()
    }
    fn write_cvar_string(&mut self, name: &str, value: &[u8]) {
        self.written_cvars.push((name.to_string(), value.to_vec()));
        self.set_cvar(name, value);
    }
    fn enable_text_input(&mut self, enable: bool) {
        self.text_input_enabled = enable;
    }
    fn cursor_in_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool {
        // UI_CursorInRect: границы включительно
        if self.cursor_x < x || self.cursor_x > x + w {
            return false;
        }
        if self.cursor_y < y || self.cursor_y > y + h {
            return false;
        }
        true
    }
    fn cursor_x(&self) -> i32 {
        self.cursor_x
    }
    fn screen_height(&self) -> f32 {
        self.screen_height
    }
    fn scale_x(&self) -> f32 {
        self.scale_x
    }
    fn scale_y(&self) -> f32 {
        self.scale_y
    }
    fn outline_width(&self) -> i32 {
        self.outline_width
    }
    fn real_time(&self) -> i32 {
        self.real_time
    }
    fn base_vid_init(&mut self) {
        self.base_vid_init_calls += 1;
    }
    fn base_event(&mut self, ev: i32) {
        self.base_events.push(ev);
    }
    fn base_key_value_data(&mut self, key: &str, data: &str) -> bool {
        self.base_key_value_calls.push((key.to_string(), data.to_string()));
        true
    }
    fn on_cvar_change(&mut self) {
        self.cvar_changes += 1;
    }
    fn on_cvar_write(&mut self) -> bool {
        self.cvar_write_hook_calls += 1;
        false
    }
}

impl FieldRender for FixedFontBackend {
    fn draw_string(
        &mut self,
        font: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: &[u8],
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    ) {
        self.draw_calls.push(DrawCall::DrawString {
            font,
            x,
            y,
            w,
            h,
            text: text.to_vec(),
            color,
            char_h,
            justify,
            flags,
        });
    }
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str) {
        self.draw_calls.push(DrawCall::DrawPic(pos, size, color, pic.to_string()));
    }
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
        self.draw_calls.push(DrawCall::FillRect(pos, size, color));
    }
    fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
        self.draw_calls.push(DrawCall::DrawRectangle(pos, size, color));
    }
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
        self.draw_calls.push(DrawCall::SetTextColor(r, g, b));
    }
    fn draw_console_string(&mut self, x: i32, y: i32, text: &[u8]) {
        self.draw_calls.push(DrawCall::ConsoleString(x, y, text.to_vec()));
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    /// Поле с моноширинным шрифтом 10px, scChSize=10 (масштаб 1:1).
    fn setup() -> (MenuField, FixedFontBackend) {
        let mut f = MenuField::new();
        f.sc_ch_size = 10;
        f.sc_size = Size::new(200, 32);
        f.init(); // iMaxLength: 0 -> 255
        (f, FixedFontBackend::new(10))
    }

    fn type_str(f: &mut MenuField, b: &mut FixedFontBackend, s: &str) {
        for ch in s.bytes() {
            f.char_input(b, ch as i32);
        }
    }

    #[test]
    fn ctor_defaults() {
        let f = MenuField::new();
        assert_eq!(f.i_flags, QMF_DROPSHADOW);
        assert_eq!(f.e_text_alignment, QM_CENTER);
        assert_eq!(f.size, Size::new(200, 32));
        assert_eq!(f.i_max_length, 0);
        assert!(f.b_allow_colorstrings && !f.b_hide_input && !f.b_numbers_only);
        assert_eq!(f.sz_background, None);
        assert!(f.buffer_bytes().is_empty());
        assert_eq!((f.cursor(), f.scroll(), f.real_width()), (0, 0, 0));
    }

    #[test]
    fn init_maxlength_rules() {
        let mut f = MenuField::new();
        f.init();
        assert_eq!(f.i_max_length, 255); // 0 -> ++1 -> вне (1,256) -> 255
        let mut g = MenuField::new();
        g.i_max_length = 10;
        g.init();
        assert_eq!(g.i_max_length, 11);
        g.i_max_length = 254;
        g.init();
        assert_eq!(g.i_max_length, 255);
        g.i_max_length = 255;
        g.init();
        assert_eq!(g.i_max_length, 255); // 256 >= 256 -> 255
        g.i_max_length = 1;
        g.init();
        assert_eq!(g.i_max_length, 2); // 1++ = 2, попадает в (1, 256) — без сброса
    }

    #[test]
    fn vid_init_uses_old_real_width_quirk() {
        let (mut f, mut b) = setup();
        f.sc_size = Size::new(50, 32);
        b.outline_width = 2;
        f.set_buffer(&mut b, b"hello");
        // set_buffer при iRealWidth=0: CutText visible<=0 -> scroll 0
        assert_eq!(f.scroll(), 0);
        f.vid_init(&mut b);
        // первый VidInit: scroll по СТАРОМУ iRealWidth(0) -> 0, потом real=50-4=46
        assert_eq!(f.scroll(), 0);
        assert_eq!(f.real_width(), 46);
        assert_eq!(f.cursor(), 5);
        assert_eq!(b.base_vid_init_calls, 1);
        // второй VidInit: reverse-cut по 46 при ширине 50 -> отбросить 1 символ
        f.vid_init(&mut b);
        assert_eq!(f.scroll(), 1);
    }

    #[test]
    fn typing_insert_and_cvar_events() {
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "ab");
        assert_eq!(f.buffer_bytes(), b"ab");
        assert_eq!(f.cursor(), 2);
        assert_eq!(f.cvar_string(), b"ab");
        assert_eq!(b.cvar_changes, 2); // SetCvarString на каждый Char
        assert_eq!(b.base_events, vec![QM_CHANGED, QM_CHANGED]);
        assert!(b.written_cvars.is_empty()); // bUpdateImmediately=false
    }

    #[test]
    fn insert_mid_and_backspace_del() {
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "ab");
        assert!(f.key_down(&mut b, K_LEFTARROW));
        assert_eq!(f.cursor(), 1);
        f.char_input(&mut b, b'X' as i32);
        assert_eq!(f.buffer_bytes(), b"aXb");
        assert_eq!(f.cursor(), 2);
        assert!(f.key_down(&mut b, K_BACKSPACE));
        assert_eq!(f.buffer_bytes(), b"ab");
        assert_eq!(f.cursor(), 1);
        assert!(f.key_down(&mut b, K_DEL));
        assert_eq!(f.buffer_bytes(), b"a");
        assert_eq!(f.cursor(), 1);
        // DEL на пустом хвосте — handled, но без изменений
        let ev = b.base_events.len();
        assert!(f.key_down(&mut b, K_DEL));
        assert_eq!(f.buffer_bytes(), b"a");
        assert_eq!(b.base_events.len(), ev + 1);
    }

    #[test]
    fn home_end_left_right() {
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "abc");
        f.key_down(&mut b, K_HOME);
        assert_eq!((f.cursor(), f.scroll()), (0, 0));
        f.key_down(&mut b, K_RIGHTARROW);
        assert_eq!(f.cursor(), 1);
        f.key_down(&mut b, K_END);
        assert_eq!(f.cursor(), 3);
        f.key_down(&mut b, K_LEFTARROW);
        assert_eq!(f.cursor(), 2);
        // RIGHT на конце: cursor не двигается, но handled=true (событие есть)
        f.key_down(&mut b, K_END);
        let ev = b.base_events.len();
        assert!(f.key_down(&mut b, K_RIGHTARROW));
        assert_eq!(f.cursor(), 3);
        assert_eq!(b.base_events.len(), ev + 1);
    }

    #[test]
    fn unhandled_key_no_event() {
        let (mut f, mut b) = setup();
        assert!(!f.key_down(&mut b, 9)); // K_TAB не обрабатывается Field
        assert!(b.base_events.is_empty());
        assert_eq!(b.cvar_changes, 0);
    }

    #[test]
    fn utf8_cursor_steps_over_multibyte() {
        let (mut f, mut b) = setup();
        // "a" + Д (0xD0 0x94) + "z": ввод по байтам, как движок шлёт в Char
        for byte in [b'a', 0xD0, 0x94, b'z'] {
            f.char_input(&mut b, byte as i32);
        }
        assert_eq!(f.buffer_bytes(), b"a\xD0\x94z");
        assert_eq!(f.cursor(), 4);
        f.key_down(&mut b, K_LEFTARROW);
        assert_eq!(f.cursor(), 3);
        f.key_down(&mut b, K_LEFTARROW); // перешагивает оба байта Д
        assert_eq!(f.cursor(), 1);
        f.key_down(&mut b, K_RIGHTARROW);
        assert_eq!(f.cursor(), 3);
        f.key_down(&mut b, K_BACKSPACE); // удаляет целиком Д
        assert_eq!(f.buffer_bytes(), b"az");
        assert_eq!(f.cursor(), 1);
        // без UTF-8: шаг в 1 байт
        b.utf8 = false;
        f.key_down(&mut b, K_RIGHTARROW);
        assert_eq!(f.cursor(), 2);
    }

    #[test]
    fn overstrike_replace_and_toggle() {
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "abc");
        // INS без Shift переключает overstrike движка
        assert!(f.key_down(&mut b, K_INS));
        assert!(b.overstrike);
        f.key_down(&mut b, K_HOME);
        f.char_input(&mut b, b'X' as i32);
        assert_eq!(f.buffer_bytes(), b"Xbc");
        assert_eq!(f.cursor(), 1);
        // KP_INS без Shift — не обрабатывается (только K_INS в switch)
        assert!(!f.key_down(&mut b, K_KP_INS));
    }

    #[test]
    fn overstrike_multibyte_shrinks() {
        let (mut f, mut b) = setup();
        b.overstrike = true;
        f.set_buffer(&mut b, b"\xD0\x94x"); // Д + x, cursor в конце
        f.set_cursor(0);
        f.char_input(&mut b, b'a' as i32); // 2-байтный Д заменён 1-байтным
        assert_eq!(f.buffer_bytes(), b"ax");
        assert_eq!(f.cursor(), 1);
    }

    #[test]
    fn max_length_blocks_insert_no_event() {
        let (mut f, mut b) = setup();
        f.i_max_length = 3; // usable = 2
        type_str(&mut f, &mut b, "ab");
        let ev = b.base_events.len();
        f.char_input(&mut b, b'c' as i32); // len == max-1 -> ранний return
        assert_eq!(f.buffer_bytes(), b"ab");
        assert_eq!(b.base_events.len(), ev);
    }

    #[test]
    fn numbers_only_and_colorstring_gate() {
        let (mut f, mut b) = setup();
        f.b_numbers_only = true;
        type_str(&mut f, &mut b, "a1^2");
        assert_eq!(f.buffer_bytes(), b"12");
        let (mut f2, mut b2) = setup();
        f2.b_allow_colorstrings = false;
        type_str(&mut f2, &mut b2, "^a");
        assert_eq!(f2.buffer_bytes(), b"a");
    }

    #[test]
    fn ctrl_c_clears_ctrl_v_pastes() {
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "abc");
        f.char_input(&mut b, 3); // ctrl-c
        assert!(f.buffer_bytes().is_empty());
        assert_eq!(f.cursor(), 0);
        b.clipboard = Some(b"xy".to_vec());
        let ev = b.base_events.len();
        f.char_input(&mut b, 22); // ctrl-v: внешний Char не эмитит событие —
        assert_eq!(f.buffer_bytes(), b"xy"); // только внутренние Char'ы (2)
        assert_eq!(b.base_events.len(), ev + 2);
    }

    #[test]
    fn ctrl_a_ctrl_e_insert_control_byte_quirk() {
        // QUIRK оригинала: ctrl-a/ctrl-e ставят cursor/scroll, но НЕ return —
        // дальше по коду вставляется сам управляющий байт (0x01/0x05).
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "ab");
        f.char_input(&mut b, 1); // ctrl-a
        assert_eq!(f.buffer_bytes(), b"\x01ab");
        assert_eq!(f.cursor(), 1);
        f.char_input(&mut b, 5); // ctrl-e: cursor в конец (3), вставка 0x05
        assert_eq!(f.buffer_bytes(), b"\x01ab\x05");
        assert_eq!(f.cursor(), 4);
    }

    #[test]
    fn shift_ins_paste_via_keydown() {
        let (mut f, mut b) = setup();
        b.clipboard = Some(b"hi".to_vec());
        b.press_key(K_SHIFT);
        assert!(f.key_down(&mut b, K_INS));
        assert_eq!(f.buffer_bytes(), b"hi");
        // 2 события от внутренних Char + 1 от KeyDown handled
        assert_eq!(b.base_events.len(), 3);
        b.release_key(K_SHIFT);
        b.clipboard = Some(b"!".to_vec());
        // без Shift K_INS — toggle overstrike, не paste
        assert!(f.key_down(&mut b, K_INS));
        assert_eq!(f.buffer_bytes(), b"hi");
        assert!(b.overstrike);
        // KP_INS + Shift тоже paste
        b.press_key(K_SHIFT);
        assert!(f.key_down(&mut b, K_KP_INS));
        assert_eq!(f.buffer_bytes(), b"hi!");
        assert!(b.overstrike); // paste не трогает overstrike-флаг движка
    }

    #[test]
    fn letter_case_conversion() {
        let (mut f, mut b) = setup();
        f.e_letter_case = LetterCase::Uppercase;
        type_str(&mut f, &mut b, "aB");
        assert_eq!(f.buffer_bytes(), b"AB");
        let (mut f2, mut b2) = setup();
        f2.e_letter_case = LetterCase::Lowercase;
        type_str(&mut f2, &mut b2, "Ab");
        assert_eq!(f2.buffer_bytes(), b"ab");
    }

    #[test]
    fn right_arrow_scroll_quirk_relative_maxidx() {
        // QUIRK: maxIdx от начала buf+iScroll сравнивается с абсолютным cursor
        let (mut f, mut b) = setup();
        f.set_buffer(&mut b, b"0123456789");
        f.set_real_width(46); // влезает 4 символа по 10px
        f.set_cursor(0);
        f.set_scroll(0);
        for _ in 0..4 {
            f.key_down(&mut b, K_RIGHTARROW);
        }
        assert_eq!((f.cursor(), f.scroll()), (4, 0));
        f.key_down(&mut b, K_RIGHTARROW); // cursor 5 > maxIdx 4 -> scroll++
        assert_eq!((f.cursor(), f.scroll()), (5, 1));
        f.key_down(&mut b, K_RIGHTARROW); // maxIdx снова 4 (от scroll=1) -> scroll++
        assert_eq!((f.cursor(), f.scroll()), (6, 2));
        // END: scroll = reverse-cut -> 6
        f.key_down(&mut b, K_END);
        assert_eq!((f.cursor(), f.scroll()), (10, 6));
    }

    #[test]
    fn mouse_click_positions_cursor() {
        let (mut f, mut b) = setup();
        f.e_text_alignment = QM_LEFT;
        f.sc_pos = Point::new(10, 10);
        f.sc_size = Size::new(200, 32);
        f.size = Size::new(200, 32);
        f.set_buffer(&mut b, b"hello");
        f.set_real_width(200); // CutText в K_MOUSE1 использует iRealWidth
        b.cursor_x = 35; // 10 + 25px -> charpos 2
        b.cursor_y = 10;
        assert!(f.key_down(&mut b, K_MOUSE1));
        assert_eq!(f.cursor(), 2);
        // клик вне rect: handled=true, курсор не тронут, событие всё равно есть
        b.cursor_x = 500;
        let ev = b.base_events.len();
        assert!(f.key_down(&mut b, K_MOUSE1));
        assert_eq!(f.cursor(), 2);
        assert_eq!(b.base_events.len(), ev + 1);
        // центр: x = 10 + (200-50)/2 = 85; cursor_x=100 -> visible 15 -> charpos 1
        f.e_text_alignment = QM_CENTER;
        b.cursor_x = 100;
        f.key_down(&mut b, K_MOUSE1);
        assert_eq!(f.cursor(), 1);
    }

    #[test]
    fn key_value_data_parsing() {
        let (mut f, mut b) = setup();
        assert!(f.key_value_data(&mut b, "maxchars", "12x"));
        assert_eq!(f.i_max_length, 12);
        assert!(f.key_value_data(&mut b, "NumericInputOnly", "2"));
        assert!(f.b_numbers_only);
        assert!(f.key_value_data(&mut b, "textHidden", "0"));
        assert!(!f.b_hide_input);
        assert!(f.key_value_data(&mut b, "textHidden", "abc")); // atoi=0
        assert!(!f.b_hide_input);
        // незнакомый ключ уходит в базовый обработчик
        assert!(f.key_value_data(&mut b, "whatever", "1"));
        assert_eq!(b.base_key_value_calls.len(), 1);
        // atoi семантика
        assert_eq!(atoi("  -42z"), -42);
        assert_eq!(atoi(""), 0);
        assert_eq!(atoi("+7"), 7);
    }

    #[test]
    fn link_cvar_and_update_editable_truncation() {
        let (mut f, mut b) = setup();
        b.set_cvar("myfield", b"abcdef");
        f.i_max_length = 4; // Q_strncpy size -> влезает 3 символа + NUL
        f.link_cvar(&mut b, "myfield");
        assert_eq!(f.cvar_name(), Some("myfield"));
        assert_eq!(f.buffer_bytes(), b"abc"); // UpdateEditable усекает по iMaxLength
        assert_eq!(f.cvar_string(), b"abcdef"); // m_szString обрезан лишь CS_SIZE=64
        assert_eq!(f.cvar_original_string(), b"abcdef");
        b.set_cvar("myfield", b"1234567");
        f.update_editable(&mut b);
        assert_eq!(f.buffer_bytes(), b"123");
    }

    #[test]
    fn set_buffer_truncates_255() {
        let (mut f, mut b) = setup();
        let long = vec![b'a'; 300];
        f.set_buffer(&mut b, &long);
        assert_eq!(f.buffer_bytes().len(), 255);
        assert_eq!(f.cursor(), 255);
    }

    #[test]
    fn focus_events_toggle_text_input_and_vidinit() {
        let (mut f, mut b) = setup();
        f.set_buffer(&mut b, b"hello");
        f.set_cursor(0);
        f._event(&mut b, QM_GOTFOCUS);
        assert!(b.text_input_enabled);
        f._event(&mut b, QM_LOSTFOCUS);
        assert!(!b.text_input_enabled);
        assert_eq!(f.cursor(), 5); // VidInit поставил cursor в конец
        assert_eq!(b.base_events, vec![QM_GOTFOCUS, QM_LOSTFOCUS]);
    }

    #[test]
    fn imresized_clamps_or_vidinits() {
        let (mut f, mut b) = setup();
        b.screen_height = 480.0;
        b.scale_y = 2.0;
        f.set_buffer(&mut b, b"hi");
        // pos.y=300 -> scaled 600 > 480-200=280 -> sc_pos.y=280, без VidInit
        f.pos = Point::new(0, 300);
        let vc = b.base_vid_init_calls;
        f._event(&mut b, QM_IMRESIZED);
        assert_eq!(f.sc_pos.y, 280);
        assert_eq!(b.base_vid_init_calls, vc);
        // pos.y=10 -> scaled 20 <= 280 -> VidInit
        f.pos = Point::new(0, 10);
        f._event(&mut b, QM_IMRESIZED);
        assert_eq!(b.base_vid_init_calls, vc + 1);
        // DISABLESCAILING: originalY = pos.y без масштаба
        f.i_flags |= QMF_DISABLESCAILING;
        f.pos = Point::new(0, 300); // 300 > 280 всё равно clamp
        f.sc_pos.y = 0;
        f._event(&mut b, QM_IMRESIZED);
        assert_eq!(f.sc_pos.y, 280);
    }

    #[test]
    fn draw_focused_cursor_blink_and_bg() {
        let (mut f, mut b) = setup();
        f.is_item_at_cursor = true;
        f.sc_pos = Point::new(10, 20);
        f.sc_size = Size::new(200, 32);
        f.sz_name = "Name".to_string();
        f.color_base = 0x00112233;
        f.color_help = 0x00A0B0C0;
        f.input_bg_color = 0x00010203;
        f.input_fg_color = 0x00040506;
        type_str(&mut f, &mut b, "hi");
        b.draw_calls.clear();
        b.real_time = 0; // (0 & 499) < 250 -> курсор виден
        f.draw(&mut b);
        assert_eq!(b.draw_calls[0], DrawCall::FillRect(Point::new(10, 20), Size::new(200, 32), 0x00010203));
        assert_eq!(b.draw_calls[1], DrawCall::DrawRectangle(Point::new(10, 20), Size::new(200, 32), 0x00040506));
        let texts = b.draw_string_texts();
        assert_eq!(texts[0], b"Name"); // szName над полем
        assert_eq!(texts[1], b"hi");
        assert_eq!(texts[2], b"_"); // курсор insert-mode
        // offsets курсора: center x = 10+(200-20)/2=100, + wide("hi",size=2)=20
        match &b.draw_calls[4] {
            DrawCall::DrawString { x, y, .. } => assert_eq!((*x, *y), (120, 20)),
            other => panic!("expected cursor draw, got {:?}", other),
        }
        // фаза мигания выкл (300 & 499 = 300 >= 250): курсора нет
        b.real_time = 300;
        b.draw_calls.clear();
        f.draw(&mut b);
        assert_eq!(b.draw_string_texts(), vec![b"Name".to_vec(), b"hi".to_vec()]);
        // overstrike -> курсор-символ 11
        b.overstrike = true;
        b.real_time = 0;
        b.draw_calls.clear();
        f.draw(&mut b);
        assert_eq!(b.draw_string_texts()[2], vec![11]);
    }

    #[test]
    fn draw_grayed_unfocused_and_background() {
        let (mut f, mut b) = setup();
        f.sc_size = Size::new(200, 32);
        f.color_base = 0x111111;
        f.color_dk_grey = 0x222222;
        type_str(&mut f, &mut b, "hi");
        // unfocused: обычный текст без курсора, без highlight
        b.draw_calls.clear();
        f.draw(&mut b);
        let texts = b.draw_string_texts();
        assert_eq!(texts.last().unwrap(), &b"hi".to_vec());
        assert!(!texts.iter().any(|t| t == &b"_".to_vec()));
        // grayed: dk_grey и ранний выход (даже при фокусе курсора)
        f.i_flags |= QMF_GRAYED;
        f.is_item_at_cursor = true;
        b.draw_calls.clear();
        f.draw(&mut b);
        assert!(matches!(b.draw_calls.last(), Some(DrawCall::DrawString{color:0x222222, ..})));
        // background-картинка вместо fill/rect
        f.i_flags &= !QMF_GRAYED;
        f.sz_background = Some("gfx/pic".to_string());
        f.color_white = 0xFFFFFF;
        b.draw_calls.clear();
        f.draw(&mut b);
        assert_eq!(b.draw_calls[0], DrawCall::DrawPic(Point::new(0, 0), Size::new(200, 32), 0xFFFFFF, "gfx/pic".into()));
    }

    #[test]
    fn draw_hides_input_with_stars_per_char() {
        let (mut f, mut b) = setup();
        f.b_hide_input = true;
        // "a" + Д(2 байта) + "z" -> три звезды (по завершённому символу)
        for byte in [b'a', 0xD0, 0x94, b'z'] {
            f.char_input(&mut b, byte as i32);
        }
        f.is_item_at_cursor = true;
        b.draw_calls.clear();
        f.draw(&mut b);
        let texts = b.draw_string_texts();
        assert!(texts.iter().any(|t| t == &b"***".to_vec()), "texts={:?}", texts);
    }

    #[test]
    fn draw_scroll_guarantees_visibility() {
        let (mut f, mut b) = setup();
        f.sc_size = Size::new(45, 32); // влезает 4 символа по 10px
        f.set_buffer(&mut b, b"0123456789");
        f.is_item_at_cursor = true;
        // scroll=0: CutText(scSize.w=45) -> drawLen=4, текст "0123"
        b.draw_calls.clear();
        f.draw(&mut b);
        assert!(b.draw_string_texts().iter().any(|t| t == &b"0123".to_vec()));
        // scroll у конца: от buf+8 остаётся "89" (drawLen=2), prestep=scroll
        f.set_scroll(8);
        f.set_cursor(10);
        b.draw_calls.clear();
        f.draw(&mut b);
        assert_eq!(f.scroll(), 8); // ветка scroll+drawLen>len не срабатывает
        assert!(b.draw_string_texts().iter().any(|t| t == &b"89".to_vec()));
    }

    #[test]
    fn draw_status_notify_and_pulse_and_highlight() {
        let (mut f, mut b) = setup();
        f.sz_status_text = Some("hint".to_string());
        f.i_flags |= QMF_NOTIFY;
        f.color_help = 0x00FF8800;
        f.sc_pos = Point::new(10, 20);
        f.sc_size = Size::new(200, 32);
        b.scale_x = 2.0;
        type_str(&mut f, &mut b, "x");
        b.draw_calls.clear();
        f.draw(&mut b);
        assert_eq!(b.draw_calls[0], DrawCall::SetTextColor(0xFF, 0x88, 0x00));
        // x = 10 + 200 + 16*2 = 242
        assert_eq!(b.draw_calls[1], DrawCall::ConsoleString(242, 20, b"hint".to_vec()));
        // pulse при real_time=0: sin(0)=0 -> alpha=255*0.5=127 -> PackAlpha
        f.color_base = 0x00112233;
        f.e_focus_animation = FocusAnimation::PulseIfFocus;
        f.is_item_at_cursor = true;
        b.real_time = 0;
        b.draw_calls.clear();
        f.draw(&mut b);
        assert!(b.draw_calls.iter().any(|c| matches!(c, DrawCall::DrawString{color:0x7F112233, ..})));
        // highlight: дополнительная отрисовка цветом фокуса
        f.e_focus_animation = FocusAnimation::HighlightIfFocus;
        f.color_focus = 0x00ABCDEF;
        b.draw_calls.clear();
        f.draw(&mut b);
        assert!(b.draw_calls.iter().any(|c| matches!(c, DrawCall::DrawString{color:0x00ABCDEF, ..})));
    }

    #[test]
    fn draw_offscreen_skip_unless_keyboard_focus() {
        let (mut f, mut b) = setup();
        f.sc_pos = Point::new(0, 470);
        f.sc_size = Size::new(200, 32);
        b.screen_height = 480.0;
        // 470 > 480-32-40=408 и нет HASKEYBOARDFOCUS -> полный пропуск
        f.draw(&mut b);
        assert!(b.draw_calls.is_empty());
        f.i_flags |= QMF_HASKEYBOARDFOCUS;
        f.draw(&mut b);
        assert!(!b.draw_calls.is_empty()); // newPos.y сдвинут на 480-32-15=433
        assert!(matches!(b.draw_calls[0], DrawCall::FillRect(p, _, _) if p.y == 433));
    }

    #[test]
    fn color_strlen_quirk_skips_first_char() {
        // p++ до UtfProcessChar: "ab" -> 1 (считается только 'b'), "^1ab" -> 1
        assert_eq!(color_strlen(b"ab", true), 1);
        assert_eq!(color_strlen(b"^1ab", true), 1);
        assert_eq!(color_strlen(b"", true), 0);
        assert_eq!(color_strlen(b"a", true), 0); // p++ -> NUL -> reset -> 0
    }

    #[test]
    fn cut_text_forward_reverse_basics() {
        let mut b = FixedFontBackend::new(10);
        let fwd = b.cut_text(b"hello", 10, 46, false, false);
        assert_eq!(fwd.index, 4); // 40 < 46, пятый (50) уже >= 46
        assert!(fwd.remaining);
        assert_eq!(fwd.wide, 40);
        let rev = b.cut_text(b"hello", 10, 46, true, false);
        assert_eq!(rev.index, 1);
        assert!(rev.remaining);
        let fits = b.cut_text(b"hi", 10, 46, true, false);
        assert_eq!((fits.index, fits.remaining), (0, false));
        let empty = b.cut_text(b"", 10, 46, false, false);
        assert_eq!(empty.index, 0);
        // цветовой код пропускается при подсчёте ширины
        let col = b.cut_text(b"^1hello", 10, 46, false, false);
        assert_eq!(col.index, 6); // ^1 + 4 буквы
    }

    #[test]
    fn utf_helpers_non_utf8_and_boundaries() {
        assert_eq!(utf_move_left(b"abc", 0, false), -1); // как в C без проверки
        assert_eq!(utf_move_right(b"abc", 2, 3, false), 3);
        assert_eq!(utf_move_left(b"abc", 3, true), 2);
        assert_eq!(utf_move_left(b"abc", 1, true), 0);
        assert_eq!(utf_move_left(b"abc", 0, true), 0);
        // multibyte в середине
        assert_eq!(utf_move_right(b"\xD0\x94z", 0, 3, true), 2);
        assert_eq!(utf_move_left(b"\xD0\x94z", 2, true), 0);
    }

    #[test]
    fn clear_resets_buffer_cursor_scroll() {
        let (mut f, mut b) = setup();
        type_str(&mut f, &mut b, "abc");
        f.clear();
        assert!(f.buffer_bytes().is_empty());
        assert_eq!((f.cursor(), f.scroll()), (0, 0));
    }

    #[test]
    fn immediate_update_writes_cvar() {
        let (mut f, mut b) = setup();
        f.b_update_immediately = true;
        f.link_cvar(&mut b, "fld");
        b.written_cvars.clear();
        type_str(&mut f, &mut b, "z");
        assert_eq!(b.written_cvars.last(), Some(&("fld".to_string(), b"z".to_vec())));
    }
}
