//! Порт `xash3d/mainui/miniutl/fmtstr.h` (160 строк, Valve Source SDK miniutl).
//!
//! Что реально лежит в этом обрезанном файле (в отличие от полного
//! Source `fmtstr.h` с `CFmtStr<N>`): макрос `FmtStrVSNPrintf`,
//! константа `QUIET_TRUNCATION` и класс [`CNumStr`] — буфер на 28 байт,
//! форматирующий числа в строку «безопасно и в выражении»
//! (`"123"s`-стиль через явные конструкторы/`Set*`).
//!
//! Зависимости заголовка:
//! - `strtools.h`: `V_strlen` (только ветка `_WIN32`, см. ниже),
//!   `V_snprintf`, `V_vsnprintfRet` — локальные шиммы ниже,
//!   помечены `LOCAL DEDUP` (интегратору свести с портом strtools);
//! - `Assert` из `miniutl.h` = безусловный `assert()` из `<assert.h>`
//!   (не гейтится `NDEBUG`!) — в Rust соответствует `assert!` там, где
//!   в C стоит именно `Assert`, и `debug_assert!` в макросе усечения,
//!   где C-`Assert` при собранном с `NDEBUG` становится no-op
//!   (см. [`fmt_str_vsnprintf`]).
//!
//! Ветка `_WIN32` (`_itoa`/`_i64toa`) не портирована: значения те же,
//! что у POSIX-ветки через `V_snprintf("%d"/"%u"/"%lld"/"%llu")`,
//! портирована она.
//!
//! Закомментированный в C `SetHexUint64` (строка 134) не портирован —
//! он отключён в оригинале.

#![forbid(unsafe_code)]

use std::fmt;
use std::mem::size_of;
use std::os::raw::{c_long, c_ulong};

// =====================================================================
// Локальные алиасы типов из miniutl.h/windef (LOCAL DEDUP с types.rs)
// =====================================================================

/// LOCAL DEDUP: `int8` из miniutl — интегратору свести с `types.rs`.
#[allow(non_camel_case_types)]
pub type int8 = i8;
/// LOCAL DEDUP: `uint8` из miniutl.
#[allow(non_camel_case_types)]
pub type uint8 = u8;
/// LOCAL DEDUP: `int16` из miniutl.
#[allow(non_camel_case_types)]
pub type int16 = i16;
/// LOCAL DEDUP: `uint16` из miniutl.
#[allow(non_camel_case_types)]
pub type uint16 = u16;
/// LOCAL DEDUP: `int32` из miniutl.
#[allow(non_camel_case_types)]
pub type int32 = i32;
/// LOCAL DEDUP: `uint32` из miniutl.
#[allow(non_camel_case_types)]
pub type uint32 = u32;
/// LOCAL DEDUP: `int64` из miniutl.
#[allow(non_camel_case_types)]
pub type int64 = i64;
/// LOCAL DEDUP: `uint64` из miniutl.
#[allow(non_camel_case_types)]
pub type uint64 = u64;

// =====================================================================
// QUIET_TRUNCATION (fmtstr.h:56-60)
// =====================================================================

/// C: `#ifdef _DEBUG  #define QUIET_TRUNCATION false  #else  true`.
/// Rust-эквивалент: `debug_assertions` ↔ `_DEBUG`/`NDEBUG`
/// (не буквальный `_DEBUG`, но та же граница debug/release).
#[cfg(debug_assertions)]
pub const QUIET_TRUNCATION: bool = false;
/// C: `#ifdef _DEBUG  #define QUIET_TRUNCATION false  #else  true`.
#[cfg(not(debug_assertions))]
pub const QUIET_TRUNCATION: bool = true;

// =====================================================================
// Локальные шиммы strtools.h (LOCAL DEDUP)
// Семантика — по strtools.cpp:225-292: возвращает РЕАЛЬНО записанную
// длину (без NUL); при переполнении — bufferLen-1 и NUL в pDest[len].
// C `va_list`/`pszFormat` в Rust заменены уже отформатированной
// строкой (`&str`/`String`: всё, что зовёт макрос, — ASCII).
// =====================================================================

/// LOCAL DEDUP: шимма `V_snprintf(pDest, bufferLen, fmt, ...)`.
/// Копирует не более `dest.len()-1` байт, ставит NUL, возвращает
/// записанную длину. Байты за NUL не трогает (как C).
/// Паника на пустом буфере — аналог C `Assert(bufferLen > 0)`.
pub fn v_snprintf(dest: &mut [u8], formatted: impl AsRef<str>) -> i32 {
    assert!(!dest.is_empty(), "V_snprintf: bufferLen > 0");
    let src = formatted.as_ref().as_bytes();
    let n = src.len().min(dest.len() - 1);
    dest[..n].copy_from_slice(&src[..n]);
    dest[n] = 0;
    n as i32
}

/// LOCAL DEDUP: шимма `V_vsnprintfRet(pDest, bufferLen, fmt, va, &bTruncated)`.
/// `truncated` = `len >= bufferLen` (ровно влезший `bufferLen-1` — не усечение).
pub fn v_vsnprintf_ret(
    dest: &mut [u8],
    formatted: impl AsRef<str>,
    truncated: &mut bool,
) -> i32 {
    assert!(!dest.is_empty(), "V_vsnprintfRet: bufferLen > 0");
    *truncated = formatted.as_ref().len() >= dest.len();
    v_snprintf(dest, formatted)
}

/// Функциональная (без static) версия макроса [`fmt_str_vsnprintf!`]:
/// шаг в шаг по C-макросу, только `scAsserted` — явный счётчик вызывающего
/// (в C это `static int` на месте раскрытия макроса).
///
/// Возвращает `(formatted_length, truncated)`.
///
/// Расхождение, вынужденное Rust: в C `Assert(!bTruncated)` внутри
/// ветки `if (bTruncated ...)` — это безусловный `assert()`, т.е.
/// при `quiet == false` и `count < 5` программа умирает на первом же
/// усечении (инкремент после assert недостижим), а при сборке с
/// `NDEBUG` assert — no-op и счётчик работает. Здесь это
/// `debug_assert!`: в debug — panic на первом усечении (как C без
/// NDEBUG), в release — no-op + инкремент (как C с NDEBUG).
pub fn fmt_str_vsnprintf(
    dest: &mut [u8],
    formatted: impl AsRef<str>,
    quiet_truncation: bool,
    asserted_count: &mut i32,
) -> (i32, bool) {
    let mut truncated = false;
    let len = v_vsnprintf_ret(dest, formatted, &mut truncated);
    if !dest.is_empty() {
        let last = dest.len() - 1;
        dest[last] = 0; // C: (szBuf)[nBufSize-1] = 0;
    }
    if truncated && !quiet_truncation && *asserted_count < 5 {
        debug_assert!(!truncated, "FmtStrVSNPrintf: truncated output");
        *asserted_count += 1;
    }
    (len, truncated)
}

/// Порт C-макроса `FmtStrVSNPrintf(szBuf, nBufSize, refnFormattedLength,
/// bQuietTruncation, pszFormat, lastArg)`.
///
/// Использование (statement position):
/// `fmt_str_vsnprintf!(buf, len, QUIET_TRUNCATION, format!("{}!", x));`
/// - `buf` — `&mut [u8]` (размер буфера берётся из слайса, C-аргумент
///   `nBufSize` не нужен);
/// - `len` — место (переменная/поле), куда пишется длина;
/// - `formatted` — уже отформатированная строка (`&str` или `String`),
///   C-варианта `va_list` в Rust нет.
///
/// `static scAsserted` из C сохранён как `static AtomicI32` на месте
/// раскрытия (свой на каждое раскрытие, как в C) — но см. оговорку
/// про недостижимый инкремент в [`fmt_str_vsnprintf`].
#[macro_export]
macro_rules! fmt_str_vsnprintf {
    ($buf:expr, $len:expr, $quiet:expr, $formatted:expr) => {{
        let buf_slice: &mut [u8] = $buf;
        let mut truncated = false;
        static SC_ASSERTED: ::std::sync::atomic::AtomicI32 =
            ::std::sync::atomic::AtomicI32::new(0);
        $len = $crate::v_vsnprintf_ret(buf_slice, $formatted, &mut truncated);
        if !buf_slice.is_empty() {
            let last = buf_slice.len() - 1;
            buf_slice[last] = 0;
        }
        if truncated
            && !($quiet)
            && SC_ASSERTED.load(::std::sync::atomic::Ordering::SeqCst) < 5
        {
            debug_assert!(!truncated, "FmtStrVSNPrintf: truncated output");
            SC_ASSERTED.fetch_add(1, ::std::sync::atomic::Ordering::SeqCst);
        }
    }};
}

// =====================================================================
// C %.18g — эмуляция для SetDouble/SetFloat (fmtstr.h:120,131)
// =====================================================================

/// `printf("%.18g", f)`: 18 значащих цифр, хвостовые нули убираются,
/// стиль `%e` при `exp < -4 || exp >= 18`, иначе `%f`.
/// Реализовано через Rust `{:.17e}` (17 цифр после точки = 18 значащих,
/// корректное округление) с перестановкой точки под стиль `g`.
fn format_g18(f: f64) -> String {
    if f.is_nan() {
        // glibc: "nan" / "-nan"
        return if f.is_sign_negative() { "-nan" } else { "nan" }.to_string();
    }
    if f.is_infinite() {
        return if f.is_sign_negative() { "-inf" } else { "inf" }.to_string();
    }
    if f == 0.0 {
        // %g печатает -0 как "-0" (+0 ловится fast-path раньше).
        return if f.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let sci = format!("{:.17e}", f); // [-]d.ddddddddddddddddd eXX
    let (mantissa, exp_str) = sci.split_once('e').expect("{-17e} has e");
    let exp: i32 = exp_str.parse().expect("exponent");
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    debug_assert_eq!(digits.len(), 18);
    let sign = if negative { "-" } else { "" };
    if exp < -4 || exp >= 18 {
        let frac = digits[1..].trim_end_matches('0');
        let mut out = format!("{}{}", sign, &digits[..1]);
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
        out.push('e');
        out.push_str(&format!("{:+03}", exp)); // e+05 / e-05 / e+300
        out
    } else if exp >= 0 {
        let int_end = exp as usize + 1;
        let frac = digits[int_end..].trim_end_matches('0');
        let mut out = format!("{}{}", sign, &digits[..int_end]);
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
        out
    } else {
        // -4..=-1: 0.000ddd
        let mut frac = "0".repeat((-exp - 1) as usize);
        frac.push_str(&digits);
        let frac = frac.trim_end_matches('0');
        format!("{}0.{}", sign, frac)
    }
}

// =====================================================================
// CNumStr (fmtstr.h:62-158)
// =====================================================================

/// Размер буфера `CNumStr`: 18 цифр точности + точка + минус +
/// суффикс `e+###` + кавычки (+ NUL).
pub const NUM_STR_BUF_SIZE: usize = 28;

/// Числовая строка в фиксированном буфере на 28 байт.
///
/// C-поля `m_szBuf[28]`/`m_nLength` — `protected`; здесь приватные,
/// доступ — аксессорами ([`String`](CNumStr::string)/`Access()`-аналог
/// [`access`](CNumStr::access)/[`length`](CNumStr::length)).
/// `operator const char*()` передаётся как [`AsRef<str>`]/[`Display`]/
/// [`as_str`](CNumStr::as_str) (не `Deref`, чтобы не спорить с `len()`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CNumStr {
    buf: [u8; NUM_STR_BUF_SIZE],
    len: usize, // C: int m_nLength
}

impl CNumStr {
    /// Ёмкость буфера в байтах (включая NUL).
    pub const CAPACITY: usize = NUM_STR_BUF_SIZE;

    /// C: `CNumStr() { m_szBuf[0] = 0; m_nLength = 0; }` — пустая строка.
    pub fn new() -> Self {
        CNumStr { buf: [0; NUM_STR_BUF_SIZE], len: 0 }
    }

    /// Записать готовую строку через шимму `V_snprintf`
    /// (усечение до 27 байт, `len` = фактически записанное).
    /// Хвост за NUL зануляется — в C там остаётся старый мусор,
    /// ненаблюдаемо через C-API (строка кончается на NUL),
    /// а в Rust это даёт детерминированность.
    fn store(&mut self, s: &str) -> &str {
        self.buf = [0; NUM_STR_BUF_SIZE];
        let n = v_snprintf(&mut self.buf, s);
        self.len = n as usize;
        self.as_str()
    }

    /// Макросы `NUMSTR_FAST_DIGIT`/`NUMSTR_CHECK_FAST`: одна цифра '0'..'9'.
    fn fast_digit(&mut self, digit: u8) -> &str {
        debug_assert!(digit < 10);
        self.buf = [0; NUM_STR_BUF_SIZE];
        self.buf[0] = b'0' + digit;
        self.buf[1] = 0;
        self.len = 1;
        self.as_str()
    }

    // --- explicit-конструкторы C -> from_* --------------------------

    /// C: `explicit CNumStr(bool)` → [`set_bool`](Self::set_bool).
    pub fn from_bool(b: bool) -> Self {
        let mut s = Self::new();
        s.set_bool(b);
        s
    }
    /// C: `explicit CNumStr(int8)`.
    pub fn from_int8(v: i8) -> Self {
        let mut s = Self::new();
        s.set_int8(v);
        s
    }
    /// C: `explicit CNumStr(uint8)`.
    pub fn from_uint8(v: u8) -> Self {
        let mut s = Self::new();
        s.set_uint8(v);
        s
    }
    /// C: `explicit CNumStr(int16)`.
    pub fn from_int16(v: i16) -> Self {
        let mut s = Self::new();
        s.set_int16(v);
        s
    }
    /// C: `explicit CNumStr(uint16)`.
    pub fn from_uint16(v: u16) -> Self {
        let mut s = Self::new();
        s.set_uint16(v);
        s
    }
    /// C: `explicit CNumStr(int32)`.
    pub fn from_int32(v: i32) -> Self {
        let mut s = Self::new();
        s.set_int32(v);
        s
    }
    /// C: `explicit CNumStr(uint32)`.
    pub fn from_uint32(v: u32) -> Self {
        let mut s = Self::new();
        s.set_uint32(v);
        s
    }
    /// C: `explicit CNumStr(int64)`.
    pub fn from_int64(v: i64) -> Self {
        let mut s = Self::new();
        s.set_int64(v);
        s
    }
    /// C: `explicit CNumStr(uint64)`.
    pub fn from_uint64(v: u64) -> Self {
        let mut s = Self::new();
        s.set_uint64(v);
        s
    }
    /// C: `explicit CNumStr(long)`: `sizeof(long)==4 ? int32 : int64`.
    /// В Rust «C long» — [`c_long`] (i64 на LP64/Linux, i32 на Windows);
    /// диспетчеризация по размеру сохранена дословно.
    pub fn from_c_long(v: c_long) -> Self {
        let mut s = Self::new();
        s.set_c_long(v);
        s
    }
    /// C: `explicit CNumStr(unsigned long)`.
    pub fn from_c_ulong(v: c_ulong) -> Self {
        let mut s = Self::new();
        s.set_c_ulong(v);
        s
    }
    /// C: `explicit CNumStr(double)`.
    pub fn from_double(f: f64) -> Self {
        let mut s = Self::new();
        s.set_double(f);
        s
    }
    /// C: `explicit CNumStr(float)`.
    pub fn from_float(f: f32) -> Self {
        let mut s = Self::new();
        s.set_float(f);
        s
    }

    // --- Set* --------------------------------------------------------
    // Fast-check дословно как макрос NUMSTR_CHECK_FAST(val, utype):
    // `(utype)val < 10` — т.е. для знаковых типов быстрым путём идут
    // только 0..=9 (отрицательные после каста в unsigned большие).

    /// C: `SetBool(bool)` — `NUMSTR_FAST_DIGIT(b & 1)`.
    pub fn set_bool(&mut self, b: bool) -> &str {
        self.fast_digit((b as u8) & 1)
    }

    /// C: `SetInt8(int8)` — быстрый путь при `(uint8)v < 10`, иначе `"%d"`.
    pub fn set_int8(&mut self, v: i8) -> &str {
        if (v as u8) < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetUint8(uint8)`.
    pub fn set_uint8(&mut self, v: u8) -> &str {
        if v < 10 {
            return self.fast_digit(v);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetInt16(int16)` — `(uint16)v < 10`, иначе `"%d"`.
    pub fn set_int16(&mut self, v: i16) -> &str {
        if (v as u16) < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetUint16(uint16)`.
    pub fn set_uint16(&mut self, v: u16) -> &str {
        if v < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetInt32(int32)` — `(uint32)v < 10`, иначе `"%d"`.
    pub fn set_int32(&mut self, v: i32) -> &str {
        if (v as u32) < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetUint32(uint32)` — иначе `"%u"`.
    pub fn set_uint32(&mut self, v: u32) -> &str {
        if v < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetInt64(int64)` — `(uint64)v < 10`, иначе `"%lld"`.
    pub fn set_int64(&mut self, v: i64) -> &str {
        if (v as u64) < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `SetUint64(uint64)` — иначе `"%llu"`.
    pub fn set_uint64(&mut self, v: u64) -> &str {
        if v < 10 {
            return self.fast_digit(v as u8);
        }
        let tmp = v.to_string();
        self.store(&tmp)
    }
    /// C: `Set*` для `long` через конструктор: `sizeof(long)==4` →
    /// int32, иначе int64. На LP64 `c_long` == i64, отдельный
    /// `From<c_long>` не делается (конфликт с `From<i64>` — тот же тип).
    pub fn set_c_long(&mut self, v: c_long) -> &str {
        if size_of::<c_long>() == 4 {
            self.set_int32(v as i32)
        } else {
            self.set_int64(v as i64)
        }
    }
    /// C: для `unsigned long` аналогично (`uint32`/`uint64`).
    pub fn set_c_ulong(&mut self, v: c_ulong) -> &str {
        if size_of::<c_ulong>() == 4 {
            self.set_uint32(v as u32)
        } else {
            self.set_uint64(v as u64)
        }
    }

    /// C: `SetDouble(double)`:
    /// `+0.0` (без signbit) → `"0"`, `1.0` → `"1"`, иначе `"%.18g"`.
    /// (`-0.0` fast-path не ловит и печатается как `"-0"`.)
    pub fn set_double(&mut self, f: f64) -> &str {
        if f == 0.0 && !f.is_sign_negative() {
            return self.fast_digit(0);
        }
        if f == 1.0 {
            return self.fast_digit(1);
        }
        let tmp = format_g18(f);
        self.store(&tmp)
    }

    /// C: `SetFloat(float)` — то же, но `"%.18g"` от `(double)f`
    /// (float в varargs промоутится в double, как и здесь).
    pub fn set_float(&mut self, f: f32) -> &str {
        if f == 0.0 && !f.is_sign_negative() {
            return self.fast_digit(0);
        }
        if f == 1.0 {
            return self.fast_digit(1);
        }
        let tmp = format_g18(f as f64);
        self.store(&tmp)
    }

    // --- доступ ------------------------------------------------------

    /// C: `operator const char*()` / `String() const` → строка без NUL.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    /// C: `String() const char*` — алиас [`as_str`](Self::as_str).
    pub fn string(&self) -> &str {
        self.as_str()
    }

    /// C: `char *Access()` — сырой буфер (включая NUL и хвост).
    /// Правка через него обязана сама поддерживать инвариант
    /// «NUL в `[len]`» и актуальность `len` — как в C.
    pub fn access(&mut self) -> &mut [u8; NUM_STR_BUF_SIZE] {
        &mut self.buf
    }

    /// Сырой буфер только для чтения (аналог чтения `Access()`/`String()`
    /// побайтно, с хвостом за NUL).
    pub fn buffer(&self) -> &[u8; NUM_STR_BUF_SIZE] {
        &self.buf
    }

    /// C: `int Length() const`.
    pub fn length(&self) -> i32 {
        self.len as i32
    }

    /// Длина в байтах (Rust-`len`, та же величина, что [`length`](Self::length)).
    pub fn len(&self) -> usize {
        self.len
    }

    /// Пустая ли строка.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// C: `AddQuotes()` — сдвинуть вправо на 1, поставить `"` по краям.
    /// C-assert `m_nLength + 2 <= 28` сохранён (`assert!`, т.к. в C это
    /// безусловный `Assert`).
    ///
    /// Off-by-one оригинала: при `len == 26` assert проходит, кавычки
    /// занимают байты 0 и 27, а вот `m_szBuf[28] = 0` в C — запись
    /// за буфер. В Rust при `len+2 == 28` NUL просто не пишется:
    /// строка читается по `len`, содержимое то же, UB нет.
    pub fn add_quotes(&mut self) {
        assert!(
            self.len + 2 <= NUM_STR_BUF_SIZE,
            "CNumStr::AddQuotes: m_nLength + 2 <= 28"
        );
        self.buf.copy_within(0..self.len, 1);
        self.buf[0] = b'"';
        self.buf[self.len + 1] = b'"';
        self.len += 2;
        if self.len < NUM_STR_BUF_SIZE {
            self.buf[self.len] = 0;
        }
    }

    // --- C-имена (алиасы для тех, кто портирует вызывающий код) ----

    /// C-алиас: `SetBool`.
    #[allow(non_snake_case)]
    pub fn SetBool(&mut self, b: bool) -> &str {
        self.set_bool(b)
    }
    /// C-алиас: `SetInt8`.
    #[allow(non_snake_case)]
    pub fn SetInt8(&mut self, v: i8) -> &str {
        self.set_int8(v)
    }
    /// C-алиас: `SetUint8`.
    #[allow(non_snake_case)]
    pub fn SetUint8(&mut self, v: u8) -> &str {
        self.set_uint8(v)
    }
    /// C-алиас: `SetInt16`.
    #[allow(non_snake_case)]
    pub fn SetInt16(&mut self, v: i16) -> &str {
        self.set_int16(v)
    }
    /// C-алиас: `SetUint16`.
    #[allow(non_snake_case)]
    pub fn SetUint16(&mut self, v: u16) -> &str {
        self.set_uint16(v)
    }
    /// C-алиас: `SetInt32`.
    #[allow(non_snake_case)]
    pub fn SetInt32(&mut self, v: i32) -> &str {
        self.set_int32(v)
    }
    /// C-алиас: `SetUint32`.
    #[allow(non_snake_case)]
    pub fn SetUint32(&mut self, v: u32) -> &str {
        self.set_uint32(v)
    }
    /// C-алиас: `SetInt64`.
    #[allow(non_snake_case)]
    pub fn SetInt64(&mut self, v: i64) -> &str {
        self.set_int64(v)
    }
    /// C-алиас: `SetUint64`.
    #[allow(non_snake_case)]
    pub fn SetUint64(&mut self, v: u64) -> &str {
        self.set_uint64(v)
    }
    /// C-алиас: `SetDouble`.
    #[allow(non_snake_case)]
    pub fn SetDouble(&mut self, f: f64) -> &str {
        self.set_double(f)
    }
    /// C-алиас: `SetFloat`.
    #[allow(non_snake_case)]
    pub fn SetFloat(&mut self, f: f32) -> &str {
        self.set_float(f)
    }
    /// C-алиас: `String()`.
    #[allow(non_snake_case)]
    pub fn String(&self) -> &str {
        self.as_str()
    }
    /// C-алиас: `Access()`.
    #[allow(non_snake_case)]
    pub fn Access(&mut self) -> &mut [u8; NUM_STR_BUF_SIZE] {
        self.access()
    }
    /// C-алиас: `Length()`.
    #[allow(non_snake_case)]
    pub fn Length(&self) -> i32 {
        self.length()
    }
    /// C-алиас: `AddQuotes()`.
    #[allow(non_snake_case)]
    pub fn AddQuotes(&mut self) {
        self.add_quotes()
    }
}

impl Default for CNumStr {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for CNumStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for CNumStr {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Debug for CNumStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CNumStr({:?})", self.as_str())
    }
}

// From<T> — Rust-эквиваленты explicit-конструкторов (c_long/c_ulong на
// LP64 совпадают с i64/u64, поэтому отдельные From для них невозможны,
// есть from_c_long/from_c_ulong).
macro_rules! from_impl {
    ($t:ty, $ctor:ident) => {
        impl From<$t> for CNumStr {
            fn from(v: $t) -> Self {
                Self::$ctor(v)
            }
        }
    };
}
from_impl!(bool, from_bool);
from_impl!(i8, from_int8);
from_impl!(u8, from_uint8);
from_impl!(i16, from_int16);
from_impl!(u16, from_uint16);
from_impl!(i32, from_int32);
from_impl!(u32, from_uint32);
from_impl!(i64, from_int64);
from_impl!(u64, from_uint64);
from_impl!(f32, from_float);
from_impl!(f64, from_double);

// =====================================================================
// Tests
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_bool() {
        let s = CNumStr::new();
        assert_eq!(s.as_str(), "");
        assert_eq!(s.length(), 0);
        assert_eq!(s.len(), 0);
        assert!(s.is_empty());
        assert_eq!(s.buffer()[0], 0);
        assert_eq!(CNumStr::from_bool(true).as_str(), "1");
        assert_eq!(CNumStr::from_bool(false).as_str(), "0");
        let mut s = CNumStr::new();
        assert_eq!(s.set_bool(true), "1");
        assert_eq!(s.set_bool(false), "0");
        assert_eq!(s.Length(), 1);
    }

    #[test]
    fn int_fast_and_slow_paths() {
        // fast: только 0..=9
        assert_eq!(CNumStr::from_int8(0).as_str(), "0");
        assert_eq!(CNumStr::from_int8(9).as_str(), "9");
        assert_eq!(CNumStr::from_uint8(9).as_str(), "9");
        assert_eq!(CNumStr::from_int16(9).as_str(), "9");
        assert_eq!(CNumStr::from_uint16(9).as_str(), "9");
        assert_eq!(CNumStr::from_int32(9).as_str(), "9");
        assert_eq!(CNumStr::from_uint32(9).as_str(), "9");
        assert_eq!(CNumStr::from_int64(9).as_str(), "9");
        assert_eq!(CNumStr::from_uint64(9).as_str(), "9");
        // slow: 10 и отрицательные (каст в unsigned большой, не fast)
        assert_eq!(CNumStr::from_int8(10).as_str(), "10");
        assert_eq!(CNumStr::from_int8(-1).as_str(), "-1");
        assert_eq!(CNumStr::from_int8(-128).as_str(), "-128");
        assert_eq!(CNumStr::from_uint8(255).as_str(), "255");
        assert_eq!(CNumStr::from_int16(-9).as_str(), "-9");
        assert_eq!(CNumStr::from_int16(-32768).as_str(), "-32768");
        assert_eq!(CNumStr::from_uint16(65535).as_str(), "65535");
        assert_eq!(CNumStr::from_int32(-2147483648).as_str(), "-2147483648");
        assert_eq!(CNumStr::from_uint32(4294967295).as_str(), "4294967295");
        assert_eq!(CNumStr::from_int64(i64::MIN).as_str(), "-9223372036854775808");
        assert_eq!(CNumStr::from_uint64(u64::MAX).as_str(), "18446744073709551615");
        assert_eq!(CNumStr::from_int64(-1).as_str(), "-1");
    }

    #[test]
    fn c_long_dispatch() {
        // LP64 Linux: c_long == i64, c_ulong == u64
        assert_eq!(CNumStr::from_c_long(9).as_str(), "9");
        assert_eq!(CNumStr::from_c_long(-42).as_str(), "-42");
        assert_eq!(CNumStr::from_c_ulong(42).as_str(), "42");
        let mut s = CNumStr::new();
        assert_eq!(s.set_c_long(10), "10");
        assert_eq!(s.set_c_ulong(10), "10");
    }

    #[test]
    fn from_traits() {
        assert_eq!(CNumStr::from(true).as_str(), "1");
        assert_eq!(CNumStr::from(-5i8).as_str(), "-5");
        assert_eq!(CNumStr::from(5u16).as_str(), "5");
        assert_eq!(CNumStr::from(1.5f32).as_str(), "1.5");
        assert_eq!(CNumStr::from(1.5f64).as_str(), "1.5");
        let s = CNumStr::from(42i32);
        assert_eq!(format!("{}", s), "42");
        assert_eq!(s.as_ref() as &str, "42");
        assert_eq!(s.string(), "42");
        assert_eq!(s.String(), "42");
        assert_eq!(CNumStr::default().as_str(), "");
    }

    #[test]
    fn double_fast_and_g_format() {
        assert_eq!(CNumStr::from_double(0.0).as_str(), "0");
        assert_eq!(CNumStr::from_double(-0.0).as_str(), "-0"); // signbit -> не fast
        assert_eq!(CNumStr::from_double(1.0).as_str(), "1");
        assert_eq!(CNumStr::from_double(-1.0).as_str(), "-1");
        assert_eq!(CNumStr::from_double(1.5).as_str(), "1.5");
        assert_eq!(CNumStr::from_double(100.0).as_str(), "100");
        assert_eq!(CNumStr::from_double(0.1).as_str(), "0.100000000000000006");
        assert_eq!(CNumStr::from_double(123.456).as_str(), "123.456000000000003");
        assert_eq!(CNumStr::from_double(0.0001).as_str(), "0.000100000000000000005");
        assert_eq!(CNumStr::from_double(1e-5).as_str(), "1.00000000000000008e-05");
        assert_eq!(CNumStr::from_double(1e17).as_str(), "100000000000000000");
        assert_eq!(CNumStr::from_double(1e18).as_str(), "1e+18");
        assert_eq!(CNumStr::from_double(1e300).as_str(), "1.00000000000000005e+300");
        assert_eq!(CNumStr::from_double(5e-324).as_str(), "4.94065645841246544e-324");
        assert_eq!(CNumStr::from_double(f64::INFINITY).as_str(), "inf");
        assert_eq!(CNumStr::from_double(f64::NEG_INFINITY).as_str(), "-inf");
        assert_eq!(CNumStr::from_double(f64::NAN).as_str(), "nan");
        assert_eq!(CNumStr::from_double(-f64::NAN).as_str(), "-nan");
    }

    #[test]
    fn float_promotion_to_double() {
        assert_eq!(CNumStr::from_float(0.0).as_str(), "0");
        assert_eq!(CNumStr::from_float(-0.0).as_str(), "-0");
        assert_eq!(CNumStr::from_float(1.0).as_str(), "1");
        assert_eq!(CNumStr::from_float(1.5).as_str(), "1.5");
        // (double)0.1f = 0.10000000149011612..., %.18g:
        assert_eq!(CNumStr::from_float(0.1).as_str(), "0.100000001490116119");
        assert_eq!(CNumStr::from_float(3.14).as_str(), "3.1400001049041748");
    }

    #[test]
    fn reuse_overwrites_stale_tail() {
        let mut s = CNumStr::from_uint64(u64::MAX);
        assert_eq!(s.as_str(), "18446744073709551615");
        assert_eq!(s.set_bool(true), "1");
        assert_eq!(s.as_str(), "1");
        assert_eq!(s.length(), 1);
        assert_eq!(s.buffer()[1], 0);
        assert_eq!(s.buffer()[2], 0); // хвост зануляется (расхождение с C, см. store)
    }

    #[test]
    fn add_quotes_cases() {
        let mut s = CNumStr::from_int32(42);
        s.add_quotes();
        assert_eq!(s.as_str(), "\"42\"");
        assert_eq!(s.length(), 4);

        let mut e = CNumStr::new();
        e.AddQuotes();
        assert_eq!(e.as_str(), "\"\"");
        assert_eq!(e.length(), 2);

        // len == 26: C-assert проходит, кавычки в 0 и 27, NUL не пишется (C-баг)
        let mut big = CNumStr::new();
        big.store("abcdefghijklmnopqrstuvwxyz"); // 26
        big.add_quotes();
        assert_eq!(big.length(), 28);
        assert_eq!(big.as_str(), "\"abcdefghijklmnopqrstuvwxyz\"");
    }

    #[test]
    #[should_panic]
    fn add_quotes_overflow_panics() {
        let mut s = CNumStr::new();
        s.store("abcdefghijklmnopqrstuvwxyz1"); // 27: 27+2 > 28
        s.add_quotes();
    }

    #[test]
    fn snprintf_shims() {
        let mut buf = [0xFFu8; 4];
        assert_eq!(v_snprintf(&mut buf, "abcdef"), 3);
        assert_eq!(&buf, b"abc\0");

        let mut buf = [0xFFu8; 4];
        let mut trunc = false;
        assert_eq!(v_vsnprintf_ret(&mut buf, "abc", &mut trunc), 3);
        assert!(!trunc); // ровно влезло
        assert_eq!(&buf, b"abc\0");

        let mut buf = [0xFFu8; 4];
        assert_eq!(v_vsnprintf_ret(&mut buf, "abcd", &mut trunc), 3);
        assert!(trunc);
        assert_eq!(&buf, b"abc\0");
    }

    #[test]
    fn fmt_str_vsnprintf_fn_quiet() {
        let mut buf = [0u8; 8];
        let mut count = 0i32;
        let (len, trunc) = fmt_str_vsnprintf(&mut buf, "hello world", true, &mut count);
        assert_eq!(len, 7);
        assert!(trunc);
        assert_eq!(&buf[..7], b"hello w");
        assert_eq!(count, 0); // quiet — assert не срабатывает, счётчик не тронут

        let mut buf = [0u8; 8];
        let (len, trunc) = fmt_str_vsnprintf(&mut buf, "hi", QUIET_TRUNCATION, &mut count);
        assert_eq!((len, trunc), (2, false));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "FmtStrVSNPrintf")]
    fn fmt_str_vsnprintf_fn_nonquiet_truncation_panics_in_debug() {
        let mut buf = [0u8; 4];
        let mut count = 0i32;
        let _ = fmt_str_vsnprintf(&mut buf, "toolong", false, &mut count);
    }

    #[test]
    #[allow(unused_assignments)]
    fn fmt_str_vsnprintf_macro() {
        let mut buf = [0u8; 8];
        let mut len: i32 = -1;
        fmt_str_vsnprintf!(&mut buf, len, QUIET_TRUNCATION, format!("{}={}", "key", 42));
        assert_eq!(len, 6);
        assert_eq!(&buf[..6], b"key=42");
        assert_eq!(buf[7], 0); // (szBuf)[nBufSize-1] = 0

        let mut buf = [0u8; 16];
        let mut len: i32 = -1;
        fmt_str_vsnprintf!(&mut buf, len, true, "hi");
        assert_eq!(len, 2);
        assert_eq!(&buf[..2], b"hi");
    }

    #[test]
    fn quiet_truncation_matches_build_mode() {
        assert_eq!(QUIET_TRUNCATION, !cfg!(debug_assertions));
    }

    #[test]
    fn copy_clone_and_aliases() {
        let a = CNumStr::from_int64(-1234567890123);
        let b = a;
        assert_eq!(a, b);
        let c = a.clone();
        assert_eq!(c.as_str(), "-1234567890123");
        let mut d = CNumStr::new();
        assert_eq!(d.SetInt32(7), "7");
        assert_eq!(d.SetDouble(2.5), "2.5");
        assert_eq!(d.SetFloat(0.5f32), "0.5");
        d.Access()[0] = b'9'; // сырой доступ как в C; инвариант — на вызывающем
        assert_eq!(d.as_str(), "9.5");
        assert_eq!(format!("{:?}", CNumStr::from_int32(3)), "CNumStr(\"3\")");
    }
}
