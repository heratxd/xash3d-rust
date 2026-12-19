//! Порт `xash3d/mainui/Utils.h` (268 строк) + `Utils.cpp` (626 строк).
//!
//! Чистые хелперы (цвета, строки с `^N`, UTF-машина, `COM_FileBase`,
//! `Info_ValueForKey`, `Q_strncpy`, `UI_FadeAlpha`, имена, экранирование
//! команд) портированы по-настоящему, со всеми багами оригинала там, где
//! они определены (см. `color_str_len`).
//!
//! Движковые зависимости (`EngFuncs::*`, `gpGlobals`, `uiStatic`,
//! `CBMP` из `BMPUtils.h`, `netadr_t`, экспорты `UI_*`) сведены в
//! локальные трейты/минимальные типы, помеченные `dedup`: при интеграции
//! их надо заменить каноническими определениями из соседних батчей.

// ---------------------------------------------------------------- constants

pub const MAX_INFO_STRING: usize = 256; // engine limit (Utils.h:30)
pub const CS_SIZE: usize = 64;
pub const CS_TIME: usize = 16;
pub const MAX_SCOREBOARDNAME: usize = 32;

// Коды клавиш: dedup, `engine/keydefs.h` (K_A_BUTTON=K_AUX1=207, K_B_BUTTON=K_AUX2=208).
pub const K_ENTER: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_KP_ENTER: i32 = 169;
pub const K_A_BUTTON: i32 = 207;
pub const K_B_BUTTON: i32 = 208;
pub const K_MOUSE1: i32 = 241;
pub const K_MOUSE2: i32 = 243; // NB: в keydefs.h порядок именно такой (243 > 242)
pub const K_MOUSE3: i32 = 242;
pub const K_MOUSE4: i32 = 244;
pub const K_MOUSE5: i32 = 245;

/// RAD2DEG (Utils.h:32).
pub fn rad2deg(x: f32) -> f32 {
    x * (180.0f32 / std::f32::consts::PI)
}
/// DEG2RAD (Utils.h:33).
pub fn deg2rad(x: f32) -> f32 {
    x * (std::f32::consts::PI / 180.0f32)
}

/// `bound(min, num, max)` (mainui/Primitive.h:29) — дублируется здесь, т.к.
/// Utils.cpp его использует, а Primitive.h — соседняя пара (dedup).
pub fn bound<T: PartialOrd + Copy>(min: T, num: T, max: T) -> T {
    if num >= min {
        if num < max {
            num
        } else {
            max
        }
    } else {
        min
    }
}

// ---------------------------------------------------------------- colors

pub fn alpha(x: u32) -> u32 {
    (x & 0xFF00_0000) >> 24
}
pub fn red(x: u32) -> u32 {
    (x & 0x00FF_0000) >> 16
}
pub fn green(x: u32) -> u32 {
    (x & 0x0000_FF00) >> 8
}
pub fn blue(x: u32) -> u32 {
    x & 0xFF
}

/// PackRGBA (Utils.h:79-82), без маскировки компонент — как в C++.
pub fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}
pub fn pack_rgb(r: u32, g: u32, b: u32) -> u32 {
    pack_rgba(r, g, b, 0xFF)
}
/// UnpackRGB -> (r, g, b) вместо out-параметров.
pub fn unpack_rgb(ul_rgb: u32) -> (i32, i32, i32) {
    (
        ((ul_rgb & 0x00FF_0000) >> 16) as i32,
        ((ul_rgb & 0x0000_FF00) >> 8) as i32,
        (ul_rgb & 0xFF) as i32,
    )
}
/// UnpackRGBA -> (r, g, b, a).
pub fn unpack_rgba(ul_rgba: u32) -> (i32, i32, i32, i32) {
    let (r, g, b) = unpack_rgb(ul_rgba);
    let a = ((ul_rgba & 0xFF00_0000) >> 24) as i32;
    (r, g, b, a)
}
pub fn pack_alpha(ul_rgb: u32, ul_alpha: u32) -> u32 {
    ul_rgb | (ul_alpha << 24)
}
pub fn unpack_alpha(ul_rgba: u32) -> u32 {
    (ul_rgba & 0xFF00_0000) >> 24
}

pub fn interp_val(from: f32, to: f32, frac: f32) -> f32 {
    from + (to - from) * frac
}
/// InterpColor (Utils.h:117-124): float->uint усечение, как в C++.
pub fn interp_color(from: u32, to: u32, frac: f32) -> u32 {
    pack_rgba(
        interp_val(red(from) as f32, red(to) as f32, frac) as u32,
        interp_val(green(from) as f32, green(to) as f32, frac) as u32,
        interp_val(blue(from) as f32, blue(to) as f32, frac) as u32,
        interp_val(alpha(from) as f32, alpha(to) as f32, frac) as u32,
    )
}
pub fn remap_val(val: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    c + (d - c) * (val - a) / (b - a)
}

/// Таблица цветов `^0`..`^7`: объявлена в Utils.h:135, определена в
/// BaseMenu.cpp:81-91 (dedup — при интеграции оставить одно определение).
pub const G_I_COLOR_TABLE: [u32; 8] = [
    0xFF00_0000,
    0xFFFF_0000,
    0xFF00_FF00,
    0xFFFF_FF00,
    0xFF00_00FF,
    0xFF00_FFFF,
    0xFFF0_B418,
    0xFFFF_FFFF,
];

// ------------------------------------------------------------- globals (dedup)

/// Минимальный срез `ui_globalvars_t` (dedup: enginecallback_menu.h):
/// только поля, читаемые Utils.cpp (`time`, `scrWidth`, `scrHeight`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiGlobalVars {
    pub scr_width: i32,
    pub scr_height: i32,
    pub time: f32,
}
/// ScreenWidth (Utils.h:72).
pub fn screen_width(g: &UiGlobalVars) -> f32 {
    g.scr_width as f32
}
/// ScreenHeight (Utils.h:70).
pub fn screen_height(g: &UiGlobalVars) -> f32 {
    g.scr_height as f32
}

/// Минимальный срез `uiStatic` (dedup: BaseMenu.h): только `textInput`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiStatic {
    pub text_input: bool,
}

// ---------------------------------------------------------- engine traits (dedup)

/// Локальный заменитель `EngFuncs` (g_engfuncs, enginecallback_menu.h)
/// для вызовов из Utils.cpp. dedup при интеграции.
pub trait EngineFuncs {
    /// `EngFuncs::CompareFileTime(f1, f2, &result)` -> result.
    fn compare_file_time(&mut self, file1: &str, file2: &str) -> i32;
    /// `EngFuncs::KEY_GetBinding(key)` -> binding или None.
    fn key_get_binding(&mut self, key: i32) -> Option<String>;
    fn get_cvar_float(&mut self, name: &str) -> f32;
    fn enable_text_input(&mut self, enable: bool);
    /// `EngFuncs::COM_LoadFile(name, &length)` -> байты файла целиком.
    fn com_load_file(&mut self, filename: &str) -> Option<Vec<u8>>;
    fn com_free_file(&mut self, data: Vec<u8>);
    /// `Host_Error(msg)` (noreturn). По умолчанию — panic с тем же текстом.
    fn host_error(&mut self, message: &str) -> ! {
        panic!("Host_Error: {}", message)
    }
}

/// `EngFuncs::UtfProcessChar` как трейт (для `color_str_len`).
pub trait UtfCharEngine {
    fn utf_process_char(&mut self, input: i32) -> i32;
}

/// Порт статической машины `Con_UtfProcessChar` (Utils.cpp:435-501,
/// ветка FWGS): состояние (m, k, uc) вместо function-static.
#[derive(Clone, Copy, Debug)]
pub struct UtfProcessor {
    m: i32,
    k: i32,
    uc: i32,
}
impl Default for UtfProcessor {
    fn default() -> Self {
        Self::new()
    }
}
impl UtfProcessor {
    pub fn new() -> Self {
        UtfProcessor { m: -1, k: 0, uc: 0 }
    }
    pub fn reset(&mut self) {
        self.m = -1;
        self.k = 0;
        self.uc = 0;
    }
    /// Точная логика Utils.cpp:441-501, включая `k = m = -1` при завершении
    /// и «хвост» для байтов 0x80..0xBF в стартовом состоянии.
    pub fn process_char(&mut self, input: i32) -> i32 {
        if input == 0 {
            self.reset();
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
            self.k = 0;
            return 0;
        } else if self.k <= self.m {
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
}
impl UtfCharEngine for UtfProcessor {
    fn utf_process_char(&mut self, input: i32) -> i32 {
        self.process_char(input)
    }
}

// REMAINING audit (2026-12-19): в C++ состояние Con_UtfProcessChar —
// process-global function-static. Канон после аудита — global `Mutex`
// (W3-B135, `CON_UTF_STATE` там), этот global-вариант ему эквивалентен.
// Thread-local вариант убран: на склейке интегратор берёт ОДИН из двух
// глобалок (здесь/в B135) и зовёт его из UtfProcessor-адаптера.
static CON_UTF_STATE: std::sync::Mutex<UtfProcessor> =
    std::sync::Mutex::new(UtfProcessor { m: -1, k: 0, uc: 0 });
/// `Con_UtfProcessChar(int)` (Utils.cpp:435): process-global состояние,
/// сериализовано мьютексом (в C++ конкурентные вызовы — UB).
pub fn con_utf_process_char(input: i32) -> i32 {
    let mut st = CON_UTF_STATE.lock().unwrap_or_else(|p| p.into_inner());
    st.process_char(input)
}
/// Сброс глобального состояния (для тестов/интегратора).
pub fn con_utf_reset() {
    let mut st = CON_UTF_STATE.lock().unwrap_or_else(|p| p.into_inner());
    st.reset();
}

/// Таблица cp1251 (Utils.cpp:413-422) для ветки `XASH_DISABLE_FWGS_EXTENSIONS`.
pub const TABLE_CP1251: [i32; 64] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021, 0x20AC, 0x2030, 0x0409, 0x2039,
    0x040A, 0x040C, 0x040B, 0x040F, 0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x007F, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F, 0x00A0, 0x040E, 0x045E, 0x0408,
    0x00A4, 0x0490, 0x00A6, 0x00A7, 0x0401, 0x00A9, 0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407,
    0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7, 0x0451, 0x2116, 0x0454, 0x00BB,
    0x0458, 0x0405, 0x0455, 0x0457,
];
/// Ветка `#else` (без FWGS-extensions) `Con_UtfProcessChar` (Utils.cpp:503-512).
pub fn con_utf_process_char_no_fwgs(input: i32) -> i32 {
    if (0x80..=0xBF).contains(&input) {
        TABLE_CP1251[(input - 0x80) as usize]
    } else if (0xC0..=0xFF).contains(&input) {
        input - 0xC0 + 0x410
    } else {
        input
    }
}

// ------------------------------------------------------------------ strings

/// IsColorString (Utils.h:195) на срезе байтов начиная с `i`.
pub fn is_color_string_at(s: &[u8], i: usize) -> bool {
    i < s.len()
        && s[i] == b'^'
        && i + 1 < s.len()
        && s[i + 1] != 0
        && (b'0'..=b'9').contains(&s[i + 1])
}
pub fn is_color_string(s: &[u8]) -> bool {
    is_color_string_at(s, 0)
}

/// ASCII `stricmp` (порядок как `strcmp`, регистр a-z->A-Z). Байты >= 0x80
/// трактуются как знаковый char (как на x86 в C++).
pub fn stricmp(a: &[u8], b: &[u8]) -> i32 {
    let mut i = 0usize;
    let mut j = 0usize;
    loop {
        let mut c1 = byte_signed(a, i);
        let mut c2 = byte_signed(b, j);
        i += 1;
        j += 1;
        if c1 != c2 {
            if (b'a' as i32..=b'z' as i32).contains(&c1) {
                c1 -= b'a' as i32 - b'A' as i32;
            }
            if (b'a' as i32..=b'z' as i32).contains(&c2) {
                c2 -= b'a' as i32 - b'A' as i32;
            }
            if c1 != c2 {
                return if c1 < c2 { -1 } else { 1 };
            }
        }
        if c1 == 0 {
            return 0;
        }
    }
}
fn byte_signed(s: &[u8], i: usize) -> i32 {
    if i < s.len() {
        s[i] as i8 as i32
    } else {
        0
    }
}
fn fold_upper(c: i32) -> i32 {
    if (b'a' as i32..=b'z' as i32).contains(&c) {
        c - (b'a' as i32 - b'A' as i32)
    } else {
        c
    }
}
fn color_cmp(a: Option<&[u8]>, b: Option<&[u8]>, ci: bool) -> i32 {
    if a.is_none() || b.is_none() {
        return match (a, b) {
            (None, None) => 0,
            (None, Some(_)) => -1,
            (Some(_), None) => 1,
            (Some(_), Some(_)) => unreachable!(),
        };
    }
    let (a, b) = (a.unwrap(), b.unwrap());
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        if is_color_string_at(a, i) {
            i += 2;
        }
        if is_color_string_at(b, j) {
            j += 2;
        }
        let mut c1 = byte_signed(a, i);
        let mut c2 = byte_signed(b, j);
        i += 1;
        j += 1;
        if c1 != c2 {
            if ci {
                c1 = fold_upper(c1);
                c2 = fold_upper(c2);
            }
            if c1 != c2 {
                return if c1 < c2 { -1 } else { 1 };
            }
        }
        if c1 == 0 {
            return 0;
        }
    }
}
/// colorstrcmp (Utils.cpp:44-78): NULL -> None, `^N` пропускаются.
pub fn colorstrcmp(a: Option<&str>, b: Option<&str>) -> i32 {
    color_cmp(a.map(str::as_bytes), b.map(str::as_bytes), false)
}
/// colorstricmp (Utils.cpp:80-118).
pub fn colorstricmp(a: Option<&str>, b: Option<&str>) -> i32 {
    color_cmp(a.map(str::as_bytes), b.map(str::as_bytes), true)
}

/// ColorStrlen (Utils.cpp:120-146) поверх любого `UtfCharEngine`.
/// ВНИМАНИЕ: оригинал сначала делает `p++`, а потом скармливает движку
/// уже *следующий* символ — обычная ASCII-строка даёт len-1. Портировано
/// один в один, баг задокументирован, а не исправлен.
pub fn color_str_len<E: UtfCharEngine>(eng: &mut E, s: Option<&str>) -> i32 {
    let Some(s) = s else { return 0 };
    let bytes = s.as_bytes();
    let mut len = 0i32;
    let mut p = 0usize;
    eng.utf_process_char(0);
    while p < bytes.len() && bytes[p] != 0 {
        if is_color_string_at(bytes, p) {
            p += 2;
            continue;
        }
        p += 1;
        let c = if p < bytes.len() { bytes[p] } else { 0 };
        if eng.utf_process_char(c as i32) != 0 {
            len += 1;
        }
    }
    eng.utf_process_char(0);
    len
}
/// ColorStrlen с локальной FWGS-машиной вместо движковой.
pub fn color_str_len_local(s: Option<&str>) -> i32 {
    let mut proc = UtfProcessor::new();
    color_str_len(&mut proc, s)
}
/// Алиас под имя из Utils.h.
pub fn color_strlen(s: Option<&str>) -> i32 {
    color_str_len_local(s)
}

/// ColorPrexfixCount (Utils.cpp:148-176; написание Prexfix — из оригинала):
/// считает только байты `^N`-префиксов.
pub fn color_prefix_count(s: Option<&str>) -> i32 {
    let Some(s) = s else { return 0 };
    let bytes = s.as_bytes();
    let (mut len, mut p) = (0i32, 0usize);
    while p < bytes.len() && bytes[p] != 0 {
        if is_color_string_at(bytes, p) {
            len += 2;
            p += 2;
            continue;
        }
        p += 1;
    }
    len
}
/// Алиас с опечаткой оригинала.
pub fn color_prexfix_count(s: Option<&str>) -> i32 {
    color_prefix_count(s)
}

/// StringCopy (Utils.cpp:178-186): NULL -> None, иначе owned-копия.
pub fn string_copy(input: Option<&str>) -> Option<String> {
    input.map(str::to_owned)
}

/// COM_CompareSaves (Utils.cpp:193-205): порядок аргументов движку —
/// перевёрнутый (file2, file1), как в оригинале.
pub fn com_compare_saves<E: EngineFuncs>(eng: &mut E, a: &str, b: &str) -> i32 {
    eng.compare_file_time(b, a)
}

/// Ядро COM_FileBase (Utils.cpp:213-247) на байтах -> ownedVec.
/// Пустая строка: в C++ это чтение in[-1] (UB), здесь — пустой результат.
pub fn com_file_base_bytes(input: &[u8]) -> Vec<u8> {
    if input.is_empty() {
        return Vec::new();
    }
    let len = input.len() as i64;
    let mut end = len - 1;
    while end != 0 && !matches!(input[end as usize], b'.' | b'/' | b'\\') {
        end -= 1;
    }
    if input[end as usize] != b'.' {
        end = len - 1;
    } else {
        end -= 1;
    }
    let mut start = len - 1;
    while start >= 0 && !matches!(input[start as usize], b'/' | b'\\') {
        start -= 1;
    }
    if start < 0 || !matches!(input[start as usize], b'/' | b'\\') {
        start = 0;
    } else {
        start += 1;
    }
    if end < start {
        return Vec::new();
    }
    input[start as usize..=end as usize].to_vec()
}
/// COM_FileBase (Utils.cpp:213): имя без пути и расширения.
pub fn com_file_base(input: &str) -> String {
    String::from_utf8_lossy(&com_file_base_bytes(input.as_bytes())).into_owned()
}
/// Вариант «в готовый буфер» (как сигнатура C++ `void f(in, out)`):
/// пишет min(len, out.len()) байт и NUL, если есть место; возвращает
/// логическую длину (в C++ переполнение буфера было UB).
pub fn com_file_base_into(input: &[u8], out: &mut [u8]) -> usize {
    let base = com_file_base_bytes(input);
    let n = base.len().min(out.len());
    out[..n].copy_from_slice(&base[..n]);
    if base.len() < out.len() {
        out[base.len()] = 0;
    }
    base.len()
}

/// Info_ValueForKey (Utils.cpp:257-293) на байтах: возвращает срез исходной
/// строки (в C++ — один из двух статических буферов по 256 байт; замены
/// длиннее 255 байт оригинал писал бы за буфер — UB, здесь усечено).
/// Возврат пустого среза = «не найдено», как `""` в C++.
pub fn info_value_for_key_bytes<'a>(s: &'a [u8], key: &[u8]) -> &'a [u8] {
    let cap = MAX_INFO_STRING - 1;
    let mut idx = 0usize;
    if !s.is_empty() && s[0] == b'\\' {
        idx = 1;
    }
    loop {
        // pkey: до '\\' или '\n'; конец строки -> ""
        let pkey_start = idx;
        let mut pkey_end = idx;
        loop {
            if idx >= s.len() || s[idx] == 0 {
                return b"";
            }
            let c = s[idx];
            if c == b'\\' || c == b'\n' {
                break;
            }
            if pkey_end - pkey_start < cap {
                pkey_end += 1;
            }
            idx += 1;
        }
        idx += 1; // s++ — пропустить разделитель
        // value: до '\\', '\n' или конца
        let val_start = idx;
        let mut val_end = idx;
        while idx < s.len() {
            let c = s[idx];
            if c == b'\\' || c == b'\n' || c == 0 {
                break;
            }
            if val_end - val_start < cap {
                val_end += 1;
            }
            idx += 1;
        }
        if &s[pkey_start..pkey_end] == key {
            return &s[val_start..val_end];
        }
        if idx >= s.len() || s[idx] == 0 {
            return b"";
        }
        idx += 1; // s++ в конце тела цикла
    }
}
/// Info_ValueForKey для &str (усечение до 255 байт может разрезать UTF-символ —
/// тогда вернётся "", отмечено в NEEDS).
pub fn info_value_for_key<'a>(s: &'a str, key: &str) -> &'a str {
    let b = info_value_for_key_bytes(s.as_bytes(), key.as_bytes());
    std::str::from_utf8(b).unwrap_or("")
}

/// KEY_GetKey (Utils.cpp:301-317): перебор 0..256, case-insensitive match.
pub fn key_get_key<E: EngineFuncs>(eng: &mut E, binding: Option<&str>) -> i32 {
    let Some(binding) = binding else { return -1 };
    for i in 0..256 {
        if let Some(b) = eng.key_get_binding(i) {
            if stricmp(binding.as_bytes(), b.as_bytes()) == 0 {
                return i;
            }
        }
    }
    -1
}

/// Q_strncpy (Utils.h:153-180): копирует до NUL/конца dst, всегда
/// NUL-терминирует dst, возвращает strlen(src) без NUL (0 при пустом dst).
pub fn q_strncpy(dst: &mut [u8], src: &[u8]) -> usize {
    if dst.is_empty() {
        return 0;
    }
    let src_byte = |i: usize| if i < src.len() { src[i] } else { 0 };
    let (mut d, mut s) = (0usize, 0usize);
    let mut n = dst.len() as i64;
    if n != 0 {
        n -= 1;
        if n != 0 {
            loop {
                let c = src_byte(s);
                dst[d] = c;
                d += 1;
                s += 1;
                if c == 0 {
                    break;
                }
                n -= 1;
                if n == 0 {
                    break;
                }
            }
        }
    }
    if n == 0 {
        dst[d] = 0;
        loop {
            let c = src_byte(s);
            s += 1;
            if c == 0 {
                break;
            }
        }
    }
    s - 1
}
pub fn q_strncpy_str(dst: &mut [u8], src: &str) -> usize {
    q_strncpy(dst, src.as_bytes())
}

// --------------------------------------------------------------- fade / input

/// UI_FadeAlpha (Utils.cpp:324-352), `now` = gpGlobals->time в секундах.
pub fn ui_fade_alpha(starttime: i32, endtime: i32, now: f32) -> u32 {
    if starttime == 0 {
        return 0xFFFF_FFFF;
    }
    let time = (now * 1000.0 - starttime as f32) as i32;
    if time >= endtime {
        return 0x00FF_FFFF;
    }
    let fade_time = bound(300, endtime / 4, 10000);
    let alpha: i32 = if endtime - time < fade_time {
        bound(0.0f32, ((endtime - time) as f32 / fade_time as f32) * 255.0, 255.0) as i32
    } else {
        255
    };
    pack_rgba(255, 255, 255, alpha as u32)
}
/// UI_FadeAlpha с глобалками (полная сигнатура оригинала).
pub fn ui_fade_alpha_with_globals(starttime: i32, endtime: i32, g: &UiGlobalVars) -> u32 {
    ui_fade_alpha(starttime, endtime, g.time)
}

/// UI_EnableTextInput (Utils.cpp:354-358): флаг в uiStatic + вызов движка.
pub fn ui_enable_text_input<E: EngineFuncs>(
    eng: &mut E,
    ui_static: &mut UiStatic,
    enable: bool,
) {
    ui_static.text_input = enable;
    eng.enable_text_input(enable);
}

// ------------------------------------------------------------------ assert

/// Форматирование сообщения DBG_AssertFunction (Utils.cpp:36-40).
pub fn format_assert_failed(expr: &str, file: &str, line: i32, msg: Option<&str>) -> String {
    match msg {
        Some(m) => format!("ASSERT FAILED:\n {} \n({}@{})\n{}", expr, file, line, m),
        None => format!("ASSERT FAILED:\n {} \n({}@{})", expr, file, line),
    }
}
/// DBG_AssertFunction (только _DEBUG в C++): при false — Host_Error через трейт.
pub fn dbg_assert_function<E: EngineFuncs>(
    eng: &mut E,
    f_expr: bool,
    sz_expr: &str,
    sz_file: &str,
    sz_line: i32,
    sz_message: Option<&str>,
) {
    if f_expr {
        return;
    }
    eng.host_error(&format_assert_failed(sz_expr, sz_file, sz_line, sz_message));
}

/// Аналог ASSERT из Utils.h:38-41 (вместо Host_Error — panic с тем же текстом).
#[macro_export]
macro_rules! ui_assert {
    ($f:expr) => {
        if !$f {
            panic!(
                "ASSERT FAILED:\n {} \n({}@{})",
                stringify!($f),
                file!(),
                line!()
            )
        }
    };
}
#[macro_export]
macro_rules! ui_assert_sz {
    ($f:expr, $sz:expr) => {
        if !$f {
            panic!(
                "ASSERT FAILED:\n {} \n({}@{})\n{}",
                stringify!($f),
                file!(),
                line!(),
                $sz
            )
        }
    };
}

// ------------------------------------------------------------ utf movement

/// Con_UtfMoveLeft (Utils.cpp:523-534): байтовый указатель на предыдущий
/// печатный символ. pos==1 (и pos<=0) -> 0, как в оригинале.
pub fn con_utf_move_left(s: &[u8], pos: i32) -> i32 {
    let mut proc = UtfProcessor::new(); // Con_UtfProcessChar(0)
    if pos == 1 {
        return 0;
    }
    let mut k = 0i32;
    let mut i = 0i32;
    while i < pos - 1 {
        if i < 0 || i as usize >= s.len() {
            break; // в C++ чтение за пределами — UB
        }
        if proc.process_char(s[i as usize] as i32) != 0 {
            k = i + 1;
        }
        i += 1;
    }
    k
}
/// Con_UtfMoveRight (Utils.cpp:543-555): указатель сразу после следующего
/// печатного символа; не найден — pos+1.
pub fn con_utf_move_right(s: &[u8], pos: i32, length: i32) -> i32 {
    let mut proc = UtfProcessor::new();
    let mut i = pos;
    while i <= length {
        let c = if i >= 0 && (i as usize) < s.len() {
            s[i as usize]
        } else {
            0
        };
        if proc.process_char(c as i32) != 0 {
            return i + 1;
        }
        i += 1;
    }
    pos + 1
}

// -------------------------------------------------------------- names / keys

pub mod names {
    use super::stricmp;

    struct Prohibited {
        name: &'static str,
        substring: bool,
    }
    const PROHIBITED: [Prohibited; 7] = [
        Prohibited { name: "default", substring: false },
        Prohibited { name: "unnamed", substring: false },
        Prohibited { name: "Player", substring: false },
        Prohibited { name: "<Warrior> Player", substring: false },
        Prohibited { name: "Shinji", substring: false },
        Prohibited { name: "CSDuragiCOM", substring: true },
        Prohibited { name: "Nero Claudius", substring: true },
    ];

    /// UI::Names::CheckIsNameValid (Utils.cpp:558-598). Подстрочные записи —
    /// регистрозависимый strstr, остальные — stricmp (ASCII).
    pub fn check_is_name_valid(name: Option<&str>) -> bool {
        let Some(name) = name else { return false };
        if name.is_empty() {
            return false;
        }
        for p in &PROHIBITED {
            if p.substring {
                if name.contains(p.name) {
                    return false;
                }
            } else if stricmp(name.as_bytes(), p.name.as_bytes()) == 0 {
                return false;
            }
        }
        true
    }
}
/// Тот же CheckIsNameValid на верхнем уровне.
pub fn check_is_name_valid(name: Option<&str>) -> bool {
    names::check_is_name_valid(name)
}

pub mod key {
    use super::{K_A_BUTTON, K_B_BUTTON, K_ENTER, K_ESCAPE, K_KP_ENTER, K_MOUSE1, K_MOUSE2, K_MOUSE3, K_MOUSE4, K_MOUSE5};

    /// UI::Key::IsEscape (Utils.h:206-217; FWGS-кнопка B включена).
    pub fn is_escape(key: i32) -> bool {
        matches!(key, K_ESCAPE | K_B_BUTTON)
    }
    /// UI::Key::IsEnter (Utils.h:219-231; FWGS-кнопка A включена).
    pub fn is_enter(key: i32) -> bool {
        matches!(key, K_ENTER | K_KP_ENTER | K_A_BUTTON)
    }
    pub fn is_left_mouse(key: i32) -> bool {
        key == K_MOUSE1
    }
    pub fn is_mouse(key: i32) -> bool {
        matches!(key, K_MOUSE1 | K_MOUSE2 | K_MOUSE3 | K_MOUSE4 | K_MOUSE5)
    }
}

// ------------------------------------------------------------ escape command

/// Com_EscapeCommand (Utils.cpp:601-625) без движка: результат без финального
/// NUL; `len` — бюджет как в оригинале ("" внутри останавливает, `len>1`
/// проверяется до каждой записи, экранирующий байт может увести остаток
/// в минус ровно как в C — итоговая Vec при этом не усекается, см. NEEDS).
pub fn com_escape_command(old: &[u8], len: i32, scripting: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut remaining = len as i64;
    let mut idx = 0usize;
    while idx < old.len() {
        let c = old[idx];
        idx += 1;
        if c == 0 || remaining <= 1 {
            break;
        }
        if c == b'"' {
            out.push(b'\\');
            remaining -= 1;
        }
        if scripting && c == b'$' {
            out.push(b'$');
            remaining -= 1;
        }
        out.push(c);
        remaining -= 1;
    }
    out
}
/// Com_EscapeCommand в готовый буфер: усекает под out.len(), добавляет NUL
/// при наличии места; возвращает записанную длину без NUL.
pub fn com_escape_command_into(new_command: &mut [u8], old: &[u8], len: i32, scripting: bool) -> usize {
    let escaped = com_escape_command(old, len, scripting);
    let n = escaped.len().min(new_command.len());
    new_command[..n].copy_from_slice(&escaped[..n]);
    if n < new_command.len() {
        new_command[n] = 0;
    }
    n
}
/// Com_EscapeCommand как в C++: scripting берётся из cvar `cmd_scripting`.
pub fn com_escape_command_with_engine<E: EngineFuncs>(eng: &mut E, old: &[u8], len: i32) -> Vec<u8> {
    let scripting = eng.get_cvar_float("cmd_scripting") as i32 != 0;
    com_escape_command(old, len, scripting)
}

// --------------------------------------------------------------------- BMP

/// BI_SIZE (BMPUtils.h:22) и размер упакованного bmp_t.
pub const BI_SIZE: u32 = 40;
pub const BMP_HEADER_SIZE: usize = 54;

/// bmp_t (BMPUtils.h:26-43), packed. dedup: каноническое определение —
/// в батче BMPUtils.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BmpHeader {
    pub id: [u8; 2],
    pub file_size: u32,
    pub reserved0: u32,
    pub bitmap_data_offset: u32,
    pub bitmap_header_size: u32,
    pub width: u32,
    pub height: i32,
    pub planes: u16,
    pub bits_per_pixel: u16,
    pub compression: u32,
    pub bitmap_data_size: u32,
    pub h_res: u32,
    pub v_res: u32,
    pub colors: u32,
    pub important_colors: u32,
}
fn rd_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn rd_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
fn wr_u32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
impl BmpHeader {
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < BMP_HEADER_SIZE {
            return None;
        }
        Some(BmpHeader {
            id: [b[0], b[1]],
            file_size: rd_u32(b, 2),
            reserved0: rd_u32(b, 6),
            bitmap_data_offset: rd_u32(b, 10),
            bitmap_header_size: rd_u32(b, 14),
            width: rd_u32(b, 18),
            height: rd_u32(b, 22) as i32,
            planes: rd_u16(b, 26),
            bits_per_pixel: rd_u16(b, 28),
            compression: rd_u32(b, 30),
            bitmap_data_size: rd_u32(b, 34),
            h_res: rd_u32(b, 38),
            v_res: rd_u32(b, 42),
            colors: rd_u32(b, 46),
            important_colors: rd_u32(b, 50),
        })
    }
    pub fn to_bytes(&self) -> [u8; BMP_HEADER_SIZE] {
        let mut b = [0u8; BMP_HEADER_SIZE];
        b[0..2].copy_from_slice(&self.id);
        wr_u32(&mut b, 2, self.file_size);
        wr_u32(&mut b, 6, self.reserved0);
        wr_u32(&mut b, 10, self.bitmap_data_offset);
        wr_u32(&mut b, 14, self.bitmap_header_size);
        wr_u32(&mut b, 18, self.width);
        wr_u32(&mut b, 22, self.height as u32);
        b[26..28].copy_from_slice(&self.planes.to_le_bytes());
        b[28..30].copy_from_slice(&self.bits_per_pixel.to_le_bytes());
        wr_u32(&mut b, 30, self.compression);
        wr_u32(&mut b, 34, self.bitmap_data_size);
        wr_u32(&mut b, 38, self.h_res);
        wr_u32(&mut b, 42, self.v_res);
        wr_u32(&mut b, 46, self.colors);
        wr_u32(&mut b, 50, self.important_colors);
        b
    }
    pub fn write_into(&self, dst: &mut [u8]) {
        let bytes = self.to_bytes();
        let n = bytes.len().min(dst.len());
        dst[..n].copy_from_slice(&bytes[..n]);
    }
}

/// CBMP (BMPUtils.h:54-178) — минимальный срез, нужный Utils.cpp:
/// конструктор + LoadFile + доступы к хидеру/пикселям/палитре.
/// dedup: Increase/RemapLogo относятся к батчу BMPUtils.
#[derive(Clone, Debug)]
pub struct Bmp {
    data: Vec<u8>,
}
pub type CBMP = Bmp;
impl Bmp {
    /// Конструктор CBMP(w, h) (BMPUtils.h:59-87): ширина выравнивается до
    /// кратности 4, всегда 32-бит RGBA, пиксели обнулены.
    pub fn new(w: u32, h: u32) -> Self {
        let pixel_size: u32 = 4;
        let width = (w + 3) & !3;
        let cb_pal_bytes: u32 = 0; // UNUSED в оригинале
        let bitmap_data_offset = BMP_HEADER_SIZE as u32 + cb_pal_bytes;
        let bitmap_data_size = width.wrapping_mul(h).wrapping_mul(pixel_size);
        let file_size = bitmap_data_offset.wrapping_add(bitmap_data_size);
        let hdr = BmpHeader {
            id: *b"BM",
            file_size,
            reserved0: 0,
            bitmap_data_offset,
            bitmap_header_size: BI_SIZE,
            width,
            height: h as i32,
            planes: 1,
            bits_per_pixel: (pixel_size * 8) as u16,
            compression: 0,
            bitmap_data_size,
            h_res: 0,
            v_res: 0,
            colors: if pixel_size == 1 { 256 } else { 0 },
            important_colors: 0,
        };
        let mut data = vec![0u8; file_size as usize];
        hdr.write_into(&mut data);
        Bmp { data }
    }
    /// CBMP::LoadFile (Utils.cpp:384-411). Отличия от C++ (см. NEEDS):
    /// отрицательная высота отклоняется (в C++ — огромное выделение),
    /// копирование ограничено размером нового битмапа (в C++ — memcpy
    /// без проверки, потенциальное переполнение), на путях ошибок Vec
    /// просто дропается (в C++ — утечка через ранний return без COM_FreeFile).
    pub fn load_file<E: EngineFuncs>(eng: &mut E, filename: &str) -> Option<Self> {
        let bmp = eng.com_load_file(filename)?;
        if bmp.len() < BMP_HEADER_SIZE {
            return None;
        }
        if bmp[0] != b'B' || bmp[1] != b'M' {
            return None;
        }
        let hdr = BmpHeader::from_bytes(&bmp)?;
        if hdr.width == 0 || hdr.height == 0 || hdr.height < 0 {
            return None;
        }
        let mut ret = Bmp::new(hdr.width, hdr.height as u32);
        let n = bmp.len().min(ret.data.len());
        ret.data[..n].copy_from_slice(&bmp[..n]);
        eng.com_free_file(bmp);
        Some(ret)
    }
    pub fn get_bitmap(&mut self) -> &mut [u8] {
        &mut self.data
    }
    pub fn get_bitmap_bytes(&self) -> &[u8] {
        &self.data
    }
    pub fn get_bitmap_hdr(&self) -> Option<BmpHeader> {
        BmpHeader::from_bytes(&self.data)
    }
    pub fn get_texture_data(&self) -> &[u8] {
        match self.get_bitmap_hdr() {
            Some(h) if (h.bitmap_data_offset as usize) <= self.data.len() => {
                &self.data[h.bitmap_data_offset as usize..]
            }
            _ => &[],
        }
    }
    pub fn get_texture_data_size(&self) -> u32 {
        self.get_bitmap_hdr().map_or(0, |h| h.bitmap_data_size)
    }
    pub fn get_palette_data(&self) -> &[u8] {
        if self.data.len() > BMP_HEADER_SIZE {
            &self.data[BMP_HEADER_SIZE..]
        } else {
            &[]
        }
    }
}

// -------------------------------------------------------- UI exports (dedup)

pub const NA_UNUSED: i32 = 0;
pub const NA_LOOPBACK: i32 = 1;
pub const NA_BROADCAST: i32 = 2;
pub const NA_IP: i32 = 3;
pub const NA_IPX: i32 = 4;
pub const NA_BROADCAST_IPX: i32 = 5;

/// netadr_t (common/netadr.h:29-35). dedup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetAdr {
    pub typ: i32,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}

/// Экспорты UI_*, объявленные в Utils.h:50-65 и 145-147. Реализаций в
/// Utils.cpp нет (они живут в BaseMenu.cpp и др.) — это только трейтовый
/// контракт для интеграции, не исполняемый код (dedup/stub).
pub trait UiExports {
    fn ui_vid_init(&mut self) -> i32;
    fn ui_init(&mut self);
    fn ui_shutdown(&mut self);
    fn ui_update_menu(&mut self, fl_time: f32);
    fn ui_key_event(&mut self, key: i32, down: i32);
    fn ui_mouse_move(&mut self, x: i32, y: i32);
    fn ui_set_active_menu(&mut self, f_active: i32);
    fn ui_add_server_to_list(&mut self, adr: NetAdr, info: &str);
    fn ui_get_cursor_pos(&self) -> (i32, i32);
    fn ui_set_cursor_pos(&mut self, pos_x: i32, pos_y: i32);
    fn ui_show_cursor(&mut self, show: i32);
    fn ui_char_event(&mut self, key: i32);
    fn ui_mouse_in_rect(&self) -> i32;
    fn ui_is_visible(&self) -> i32;
    fn ui_credits_active(&self) -> i32;
    fn ui_final_credits(&mut self);
    fn ui_load_custom_strings(&mut self);
    /// L() — Localize (Utils.h:146).
    fn localize(&mut self, sz_str: &str) -> String;
    fn ui_free_custom_strings(&mut self);
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    #[derive(Default)]
    struct MockEngine {
        bindings: Vec<Option<String>>,
        compare_result: i32,
        last_compare: Option<(String, String)>,
        cvar_float: f32,
        last_cvar_name: Option<String>,
        text_input: bool,
        load_data: Option<Vec<u8>>,
        freed: bool,
    }
    impl MockEngine {
        fn new(bindings_size: usize) -> Self {
            MockEngine {
                bindings: vec![None; bindings_size],
                ..Default::default()
            }
        }
    }
    impl EngineFuncs for MockEngine {
        fn compare_file_time(&mut self, file1: &str, file2: &str) -> i32 {
            self.last_compare = Some((file1.to_owned(), file2.to_owned()));
            self.compare_result
        }
        fn key_get_binding(&mut self, key: i32) -> Option<String> {
            self.bindings.get(key as usize).cloned().flatten()
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.last_cvar_name = Some(name.to_owned());
            self.cvar_float
        }
        fn enable_text_input(&mut self, enable: bool) {
            self.text_input = enable;
        }
        fn com_load_file(&mut self, _filename: &str) -> Option<Vec<u8>> {
            self.load_data.clone()
        }
        fn com_free_file(&mut self, _data: Vec<u8>) {
            self.freed = true;
        }
        fn host_error(&mut self, message: &str) -> ! {
            panic!("{}", message)
        }
    }

    #[test]
    fn colors_pack_unpack_interp() {
        assert_eq!(pack_rgba(1, 2, 3, 4), 0x0401_0203);
        assert_eq!(pack_rgb(255, 0, 128), 0xFFFF_0080);
        assert_eq!(unpack_rgb(0xFF12_3456), (0x12, 0x34, 0x56));
        assert_eq!(unpack_rgba(0x8011_2233), (0x11, 0x22, 0x33, 0x80));
        assert_eq!(red(0xFF12_3456), 0x12);
        assert_eq!(green(0xFF12_3456), 0x34);
        assert_eq!(blue(0xFF12_3456), 0x56);
        assert_eq!(alpha(0xFF12_3456), 0xFF);
        assert_eq!(pack_alpha(0x0012_3456, 0xAB), 0xAB12_3456);
        assert_eq!(unpack_alpha(0xAB12_3456), 0xAB);
        assert_eq!(interp_val(10.0, 20.0, 0.25), 12.5);
        assert_eq!(interp_color(0xFF00_0000, 0xFFFF_0000, 0.5), 0xFF7F_0000);
        assert_eq!(remap_val(5.0, 0.0, 10.0, 100.0, 200.0), 150.0);
        assert_eq!(G_I_COLOR_TABLE[1], 0xFFFF_0000);
        assert_eq!(G_I_COLOR_TABLE[6], 0xFFF0_B418);
        assert!((rad2deg(std::f32::consts::PI) - 180.0).abs() < 1e-4);
        assert!((deg2rad(180.0) - std::f32::consts::PI).abs() < 1e-5);
    }

    #[test]
    fn bound_and_screen() {
        assert_eq!(bound(300, 100, 10000), 300);
        assert_eq!(bound(300, 5000, 10000), 5000);
        assert_eq!(bound(300, 20000, 10000), 10000);
        let g = UiGlobalVars { scr_width: 800, scr_height: 600, time: 1.5 };
        assert_eq!(screen_width(&g), 800.0);
        assert_eq!(screen_height(&g), 600.0);
    }

    #[test]
    fn color_cmp_cases() {
        assert_eq!(colorstrcmp(None, None), 0);
        assert_eq!(colorstrcmp(None, Some("")), -1);
        assert_eq!(colorstrcmp(Some(""), None), 1);
        assert_eq!(colorstrcmp(Some("^1red"), Some("red")), 0);
        assert_eq!(colorstrcmp(Some("red"), Some("^9red")), 0);
        assert_eq!(colorstrcmp(Some("Red"), Some("red")), -1); // 'R' < 'r'
        assert_eq!(colorstricmp(Some("Red"), Some("rEd")), 0);
        assert_eq!(colorstricmp(Some("^2AbC^3"), Some("aBc")), 0);
        assert_eq!(colorstrcmp(Some("abc"), Some("abd")), -1);
        assert_eq!(colorstrcmp(Some("abd"), Some("abc")), 1);
        assert_eq!(stricmp(b"AbC", b"aBc"), 0);
        assert!(is_color_string(b"^5x"));
        assert!(!is_color_string(b"^"));
        assert!(!is_color_string(b"^x"));
        assert!(!is_color_string(b"ab"));
    }

    #[test]
    fn color_strlen_faithful_bug_and_prefix() {
        // Оригинал скармливает движку следующий символ после p++:
        // "hello" (5 ascii) -> 4, "ab" -> 1.
        assert_eq!(color_strlen(Some("hello")), 4);
        assert_eq!(color_strlen(Some("ab")), 1);
        assert_eq!(color_strlen(Some("")), 0);
        assert_eq!(color_strlen(None), 0);
        // "^1hi": ви-два символа, движку ушёл 'i' и NUL -> 1.
        assert_eq!(color_strlen(Some("^1hi")), 1);
        assert_eq!(color_prefix_count(Some("^1^2ab^3")), 6);
        assert_eq!(color_prexfix_count(Some("^1^2ab^3")), 6);
        assert_eq!(color_prefix_count(Some("plain")), 0);
        assert_eq!(color_prefix_count(None), 0);
    }

    #[test]
    fn file_base_cases() {
        assert_eq!(com_file_base("path/to/file.txt"), "file");
        assert_eq!(com_file_base("file"), "file");
        assert_eq!(com_file_base("a.b/c"), "c");
        assert_eq!(com_file_base("dir\\file.bmp"), "file");
        assert_eq!(com_file_base("noext"), "noext");
        assert_eq!(com_file_base(".hidden"), ""); // как в оригинале
        assert_eq!(com_file_base(""), ""); // в C++ UB, здесь пусто
        assert_eq!(com_file_base("/a/b."), "b");
        let mut buf = [0u8; 16];
        let n = com_file_base_into(b"path/to/file.txt", &mut buf);
        assert_eq!(n, 4);
        assert_eq!(&buf[..4], b"file");
        assert_eq!(buf[4], 0);
        let mut small = [0u8; 2];
        assert_eq!(com_file_base_into(b"path/to/file.txt", &mut small), 4);
        assert_eq!(&small, b"fi");
    }

    #[test]
    fn info_value_cases() {
        assert_eq!(info_value_for_key("\\name\\Gordon\\skill\\2\\", "name"), "Gordon");
        assert_eq!(info_value_for_key("name\\Gordon\\skill\\2", "skill"), "2");
        assert_eq!(info_value_for_key("\\name\\Gordon", "missing"), "");
        assert_eq!(info_value_for_key("", "name"), "");
        assert_eq!(info_value_for_key("\\a\\1\nb\\2\n", "b"), "2");
        assert_eq!(info_value_for_key("\\a\\1\nb\\2\n", "a"), "1");
        // два вызова подряд не затирают первый результат (срезы в исходник)
        let s = "\\x\\one\\y\\two\\";
        let first = info_value_for_key(s, "x");
        let second = info_value_for_key(s, "y");
        assert_eq!(first, "one");
        assert_eq!(second, "two");
    }

    #[test]
    fn q_strncpy_cases() {
        let mut dst = [b'X'; 8];
        assert_eq!(q_strncpy(&mut dst, b"ab"), 2);
        assert_eq!(&dst[..3], &b"ab\0"[..]);
        let mut dst = [b'X'; 3];
        assert_eq!(q_strncpy(&mut dst, b"abcd"), 4);
        assert_eq!(&dst, b"ab\0");
        let mut dst = [b'X'; 3];
        assert_eq!(q_strncpy(&mut dst, b"ab"), 2);
        assert_eq!(&dst, b"ab\0");
        let mut dst = [b'X'; 1];
        assert_eq!(q_strncpy_str(&mut dst, "hello"), 5);
        assert_eq!(&dst, b"\0");
        let mut empty: [u8; 0] = [];
        assert_eq!(q_strncpy(&mut empty, b"abc"), 0);
    }

    #[test]
    fn fade_alpha_cases() {
        assert_eq!(ui_fade_alpha(0, 8000, 12.0), 0xFFFF_FFFF);
        assert_eq!(ui_fade_alpha(1000, 8000, 1.0), 0xFFFF_FFFF); // time=0, alpha=255
        assert_eq!(ui_fade_alpha(1000, 8000, 9.5), 0x00FF_FFFF); // time>=end
        // time=7900, осталось 100 из fade_time=2000 -> 12.75 -> 12
        assert_eq!(ui_fade_alpha(1000, 8000, 8.9), 0x0CFF_FFFF);
        let g = UiGlobalVars { scr_width: 0, scr_height: 0, time: 9.5 };
        assert_eq!(ui_fade_alpha_with_globals(1000, 8000, &g), 0x00FF_FFFF);
    }

    #[test]
    fn utf_processor_cases() {
        let mut p = UtfProcessor::new();
        assert_eq!(p.process_char(b'A' as i32), b'A' as i32);
        p.reset();
        // двухбайтовый: é = C3 A9 -> 0xE9
        assert_eq!(p.process_char(0xC3), 0);
        assert_eq!(p.process_char(0xA9), 0xE9);
        // трёхбайтовый: € = E2 82 AC -> 0x20AC
        assert_eq!(p.process_char(0xE2), 0);
        assert_eq!(p.process_char(0x82), 0);
        assert_eq!(p.process_char(0xAC), 0x20AC);
        // мусорный стартовый байт продолжения
        assert_eq!(p.process_char(0x80), 0);
        assert_eq!(p.process_char(0), 0); // reset
        assert_eq!(p.process_char(0xF8), 0);
        // thread-local статическая версия
        assert_eq!(con_utf_process_char(0), 0);
        assert_eq!(con_utf_process_char(0xC3), 0);
        assert_eq!(con_utf_process_char(0xA9), 0xE9);
        assert_eq!(con_utf_process_char(0), 0);
        // cp1251-ветка
        assert_eq!(con_utf_process_char_no_fwgs(0x80), 0x0402);
        assert_eq!(con_utf_process_char_no_fwgs(0xC0), 0x0410);
        assert_eq!(con_utf_process_char_no_fwgs(b'Z' as i32), b'Z' as i32);
        assert_eq!(TABLE_CP1251.len(), 64);
        assert_eq!(TABLE_CP1251[63], 0x0457);
    }

    #[test]
    fn utf_move_cases() {
        assert_eq!(con_utf_move_left(b"abc", 3), 2);
        assert_eq!(con_utf_move_left(b"abc", 1), 0);
        assert_eq!(con_utf_move_left(b"abc", 0), 0);
        assert_eq!(con_utf_move_right(b"abc", 0, 3), 1);
        assert_eq!(con_utf_move_right(b"abc", 2, 3), 3);
        // a, é(C3 A9), b
        let s = [b'a', 0xC3, 0xA9, b'b'];
        assert_eq!(con_utf_move_left(&s, 4), 3);
        assert_eq!(con_utf_move_right(&s, 1, 4), 3);
        assert_eq!(con_utf_move_right(&s, 3, 4), 4);
    }

    #[test]
    fn names_and_keys_cases() {
        assert!(!check_is_name_valid(None));
        assert!(!check_is_name_valid(Some("")));
        assert!(!check_is_name_valid(Some("Player")));
        assert!(!check_is_name_valid(Some("player")));
        assert!(!check_is_name_valid(Some("default")));
        assert!(!check_is_name_valid(Some("<Warrior> Player")));
        assert!(!check_is_name_valid(Some("Shinji")));
        assert!(!check_is_name_valid(Some("xxCSDuragiCOMxx")));
        assert!(!check_is_name_valid(Some("hello Nero Claudius !")));
        assert!(check_is_name_valid(Some("defaultx"))); // exact-only запись
        assert!(check_is_name_valid(Some("GoodName")));
        assert!(names::check_is_name_valid(Some("GoodName")));

        assert!(key::is_escape(K_ESCAPE));
        assert!(key::is_escape(K_B_BUTTON));
        assert!(!key::is_escape(K_ENTER));
        assert!(key::is_enter(K_ENTER));
        assert!(key::is_enter(K_KP_ENTER));
        assert!(key::is_enter(K_A_BUTTON));
        assert!(key::is_left_mouse(K_MOUSE1));
        assert!(!key::is_left_mouse(K_MOUSE2));
        assert!(key::is_mouse(K_MOUSE1));
        assert!(key::is_mouse(K_MOUSE3));
        assert!(key::is_mouse(K_MOUSE5));
        assert!(!key::is_mouse(K_ENTER));
    }

    #[test]
    fn escape_command_cases() {
        assert_eq!(com_escape_command(b"say hi", 64, false), b"say hi");
        assert_eq!(com_escape_command(b"say \"hi\"", 64, false), b"say \\\"hi\\\"");
        assert_eq!(com_escape_command(b"$money", 64, false), b"$money");
        assert_eq!(com_escape_command(b"$money", 64, true), b"$$money");
        assert_eq!(com_escape_command(b"a\0b", 64, false), b"a");
        // бюджет: len=2 -> один байт в цикле, дальше выход
        assert_eq!(com_escape_command(b"abcd", 2, false), b"a");
        let mut buf = [0u8; 32];
        let n = com_escape_command_into(&mut buf, b"\"x\"", 32, false);
        assert_eq!(&buf[..n], &b"\\\"x\\\""[..]);
        assert_eq!(buf[n], 0);
        // через движок: scripting из cvar cmd_scripting
        let mut eng = MockEngine::new(0);
        eng.cvar_float = 1.0;
        assert_eq!(com_escape_command_with_engine(&mut eng, b"$x", 32), b"$$x");
        assert_eq!(eng.last_cvar_name.as_deref(), Some("cmd_scripting"));
    }

    #[test]
    fn engine_trait_cases() {
        let mut eng = MockEngine::new(256);
        eng.bindings[K_MOUSE1 as usize] = Some("+attack".into());
        eng.bindings[27] = Some("escape".into());
        assert_eq!(key_get_key(&mut eng, Some("+ATTACK")), K_MOUSE1);
        assert_eq!(key_get_key(&mut eng, Some("Escape")), 27);
        assert_eq!(key_get_key(&mut eng, Some("nope")), -1);
        assert_eq!(key_get_key(&mut eng, None), -1);
        // COM_CompareSaves передаёт файлы в перевёрнутом порядке
        eng.compare_result = 7;
        assert_eq!(com_compare_saves(&mut eng, "save1.sav", "save2.sav"), 7);
        assert_eq!(
            eng.last_compare,
            Some(("save2.sav".to_owned(), "save1.sav".to_owned()))
        );
        // UI_EnableTextInput
        let mut ui = UiStatic::default();
        ui_enable_text_input(&mut eng, &mut ui, true);
        assert!(ui.text_input);
        assert!(eng.text_input);
        ui_enable_text_input(&mut eng, &mut ui, false);
        assert!(!ui.text_input && !eng.text_input);
        // string_copy
        assert_eq!(string_copy(None), None);
        assert_eq!(string_copy(Some("abc")).as_deref(), Some("abc"));
    }

    #[test]
    fn assert_cases() {
        assert_eq!(
            format_assert_failed("x > 0", "Utils.cpp", 42, None),
            "ASSERT FAILED:\n x > 0 \n(Utils.cpp@42)"
        );
        assert_eq!(
            format_assert_failed("x > 0", "Utils.cpp", 42, Some("boom")),
            "ASSERT FAILED:\n x > 0 \n(Utils.cpp@42)\nboom"
        );
        let mut eng = MockEngine::new(0);
        dbg_assert_function(&mut eng, true, "x", "f", 1, None); // не паникует
        let r = catch_unwind(AssertUnwindSafe(|| {
            dbg_assert_function(&mut eng, false, "x > 0", "Utils.cpp", 42, Some("boom"));
        }));
        assert!(r.is_err());
        crate::ui_assert!(1 + 1 == 2);
    }

    #[test]
    #[should_panic(expected = "ASSERT FAILED")]
    fn assert_macro_panics() {
        crate::ui_assert!(false);
    }

    #[test]
    fn bmp_cases() {
        let mut bmp = Bmp::new(5, 3); // ширина выровняется до 8
        let hdr = bmp.get_bitmap_hdr().unwrap();
        assert_eq!(hdr.id, *b"BM");
        assert_eq!(hdr.width, 8);
        assert_eq!(hdr.height, 3);
        assert_eq!(hdr.bitmap_header_size, BI_SIZE);
        assert_eq!(hdr.bitmap_data_offset, BMP_HEADER_SIZE as u32);
        assert_eq!(hdr.bitmap_data_size, 8 * 3 * 4);
        assert_eq!(hdr.file_size, 54 + 96);
        assert_eq!(hdr.bits_per_pixel, 32);
        assert_eq!(hdr.planes, 1);
        assert_eq!(BmpHeader::from_bytes(&hdr.to_bytes()), Some(hdr));
        bmp.get_bitmap()[54] = 0xAB;
        assert_eq!(bmp.get_texture_data()[0], 0xAB);
        assert_eq!(bmp.get_texture_data_size(), 96);
        assert_eq!(bmp.get_palette_data().len(), 96);

        // LoadFile: валидный файл
        let mut eng = MockEngine::new(0);
        eng.load_data = Some(Bmp::new(4, 2).get_bitmap_bytes().to_vec());
        let loaded = Bmp::load_file(&mut eng, "logo.bmp").expect("valid bmp");
        assert_eq!(loaded.get_bitmap_hdr().unwrap().width, 4);
        assert_eq!(loaded.get_bitmap_hdr().unwrap().height, 2);
        assert!(eng.freed);

        // слишком короткий
        let mut eng = MockEngine::new(0);
        eng.load_data = Some(vec![b'B', b'M', 1, 2]);
        assert!(Bmp::load_file(&mut eng, "x.bmp").is_none());
        // не BMP
        let mut eng = MockEngine::new(0);
        let mut bad = Bmp::new(4, 2).get_bitmap_bytes().to_vec();
        bad[0] = b'Z';
        eng.load_data = Some(bad);
        assert!(Bmp::load_file(&mut eng, "x.bmp").is_none());
        // нулевая ширина в хидере
        let mut eng = MockEngine::new(0);
        let mut zero_w = Bmp::new(4, 2).get_bitmap_bytes().to_vec();
        zero_w[18..22].copy_from_slice(&0u32.to_le_bytes());
        eng.load_data = Some(zero_w);
        assert!(Bmp::load_file(&mut eng, "x.bmp").is_none());
        // файла нет
        let mut eng = MockEngine::new(0);
        assert!(Bmp::load_file(&mut eng, "missing.bmp").is_none());
    }
}
