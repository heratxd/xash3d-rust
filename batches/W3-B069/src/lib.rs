//! Порт `stb_sprintf.h` (v1.02, Sean Barrett / Jeff Roberts, public domain)
//! на чистый Rust без зависимостей.
//!
//! # Дизайн (важно: C varargs в Rust нет)
//!
//! Оригинал — `stbsp_sprintf(char*, const char* fmt, ...)` и варианты с
//! `va_list` / callback-буфером. В Rust это невозможно буквально, поэтому:
//!
//! * Аргументы передаются срезом [`FmtArg`]: `&[FmtArg]`. Каждый `*`-width,
//!   `*`-precision и каждая конверсия потребляют ровно один элемент среза
//!   (как один `va_arg` в оригинале), кроме неизвестных конверсий и `%%` —
//!   они, как в C, аргумент не потребляют.
//! * Несовпадение типа аргумента и конверсии в C — UB; здесь — безопасная
//!   коэрция (см. [`FmtArg`]): числовые варианты взаимозаменяемы
//!   (`Int32`/`Int64`/`UInt32`/`UInt64`/`Char`/`Ptr`/`Float`), отсутствующий
//!   аргумент даёт 0 / `0.0` / `"null"` в зависимости от конверсии.
//! * `%n` в C пишет по `int*`. Здесь для этого вариант
//!   [`FmtArg::N`] с `&Cell<i32>` — безопасный аналог без `unsafe`.
//! * Ядро форматирует в любой [`CharSink`] — аналог `stbsp_vsprintfcb`,
//!   где callback получал заполненные чанки буфера. [`String`] — готовый sink.
//!
//! # Возвраты и усечение
//!
//! * [`sprintf`] / [`vsprintf`] — аналог `stbsp_sprintf`/`stbsp_vsprintf`:
//!   вся строка в `String`.
//! * [`snprintf`] / [`vsnprintf`] — аналог `stbsp_snprintf`: строка
//!   обрезается до `count-1` символов (`count` включает завершающий NUL,
//!   как размер буфера в C), а возвращаемое значение — **would-be length**
//!   (сколько символов сгенерировано всего, C99-семантика `snprintf`).
//! * [`stbsp_snprintf_compat`] — буквальная семантика данного исходника:
//!   в `stbsp_vsnprintf` результат `vsprintfcb` выбрасывается и возвращается
//!   фактически записанная длина, обрезанная до `count-1`.
//!
//! # Глобальное состояние
//!
//! В C `stbsp__period`/`stbsp__comma` — мутабельные глобалы, меняемые
//! `stbsp_set_separators()`. Здесь: thread-local
//! [`set_separators`]/[`separators`] (те же дефолты `','.'.'`) плюс явная
//! [`FormatConfig`] для `*_with_config` функций.
//!
//! # Float
//!
//! Алгоритм `stbsp__real_to_str` портирован честно на битах `f64`:
//! double-double арифметика (`ddmulthi` разрезанием 27 бит,
//! `raise_to_power10` по таблицам `bot/negbot/top/negtop` с err-таблицами,
//! `ddtoS64`, десятичная оценка `tens` с константами 617/2048 и 1233/4096,
//! округление в целочисленном домене, убийство длинных цепочек нулей).
//! `stbsp__real_to_parts` — прямое разрезание битов `f64` для `%a/%A`.

use std::cell::Cell;

// =====================================================================
// Флаги (STBSP__* в оригинале)
// =====================================================================

const LEFTJUST: u32 = 1;
const LEADINGPLUS: u32 = 2;
const LEADINGSPACE: u32 = 4;
const LEADING_0X: u32 = 8;
const LEADINGZERO: u32 = 16;
const INTMAX: u32 = 32;
const TRIPLET_COMMA: u32 = 64;
const NEGATIVE: u32 = 128;
const METRIC_SUFFIX: u32 = 256;
const HALFWIDTH: u32 = 512;
const METRIC_NOSPACE: u32 = 1024;
const METRIC_1024: u32 = 2048;
const METRIC_JEDEC: u32 = 4096;
const HALFHALFWIDTH: u32 = 8192;

/// `STBSP__SPECIAL` — `decimal_pos` для Inf/NaN в `real_to_str`.
pub const SPECIAL: i32 = 0x7000;

// =====================================================================
// CharSink — аналог callback-буфера vsprintfcb
// =====================================================================

/// Приёмник символов ядра форматирования (аналог `STBSP_SPRINTFCB`).
pub trait CharSink {
    fn push_char(&mut self, c: char);
    /// Всего символов «сгенерировано» (would-be): для усекающего sink —
    /// включая отброшенные. Используется для `%n` и возвратов `snprintf`.
    fn written(&self) -> usize;
}

impl CharSink for String {
    fn push_char(&mut self, c: char) {
        self.push(c);
    }
    fn written(&self) -> usize {
        self.chars().count()
    }
}

impl CharSink for Vec<char> {
    fn push_char(&mut self, c: char) {
        self.push(c);
    }
    fn written(&self) -> usize {
        self.len()
    }
}

/// Sink, который только считает (например, для would-be length).
#[derive(Debug, Default, Clone)]
pub struct CountingSink {
    pub count: usize,
}

impl CharSink for CountingSink {
    fn push_char(&mut self, _c: char) {
        self.count += 1;
    }
    fn written(&self) -> usize {
        self.count
    }
}

/// Усекающий sink: пишет не более `capacity` символов в `out`,
/// но `written()` всегда отдаёт would-be длину.
pub struct TruncatingSink<'a> {
    pub out: &'a mut String,
    pub capacity: usize,
    pub would_be: usize,
    pub written_chars: usize,
}

impl CharSink for TruncatingSink<'_> {
    fn push_char(&mut self, c: char) {
        self.would_be += 1;
        if self.written_chars < self.capacity {
            self.out.push(c);
            self.written_chars += 1;
        }
    }
    fn written(&self) -> usize {
        self.would_be
    }
}

/// Callback-sink: аналог `stbsp_vsprintfcb` — callback на каждый символ;
/// возврат `false` останавливает конвертацию (как NULL из callback в C),
/// и счётчик после этого замирает.
pub struct CallbackSink<F: FnMut(char) -> bool> {
    pub cb: F,
    pub count: usize,
    pub stopped: bool,
}

impl<F: FnMut(char) -> bool> CharSink for CallbackSink<F> {
    fn push_char(&mut self, c: char) {
        if self.stopped {
            return;
        }
        self.count += 1;
        if !(self.cb)(c) {
            self.stopped = true;
        }
    }
    fn written(&self) -> usize {
        self.count
    }
}

// =====================================================================
// Разделители (comma/period) — глобалы оригинала
// =====================================================================

thread_local! {
    static SEPARATORS: Cell<(char, char)> = const { Cell::new((',', '.')) };
}

/// Аналог `stbsp_set_separators(comma, period)` (thread-local).
pub fn set_separators(comma: char, period: char) {
    SEPARATORS.with(|c| c.set((comma, period)));
}

/// Текущие `(comma, period)`.
pub fn separators() -> (char, char) {
    SEPARATORS.with(|c| c.get())
}

/// Явная конфигурация разделителей (предпочтительнее глобалов).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormatConfig {
    pub comma: char,
    pub period: char,
}

impl Default for FormatConfig {
    fn default() -> Self {
        FormatConfig {
            comma: ',',
            period: '.',
        }
    }
}

impl FormatConfig {
    /// Снимок текущих thread-local разделителей.
    pub fn current() -> Self {
        let (comma, period) = separators();
        FormatConfig { comma, period }
    }
}

// =====================================================================
// Аргументы: срез вместо varargs
// =====================================================================

/// Один аргумент форматирования (замена C `va_arg`).
///
/// Коэрция при несовпадении с конверсией (в C это UB, здесь определено):
/// `Int32/Int64/UInt32/UInt64/Char/Ptr` взаимозаменяемы как целые
/// (32-битные усекаются/расширяются по знаковости источника),
/// `Float` для целой конверсии — `f as i64`/`as u64`,
/// целые для float-конверсии — `as f64`, прочие несоответствия — 0.
#[derive(Debug, Clone, Copy)]
pub enum FmtArg<'a> {
    /// `int` в C (для `%d` без `ll`, для `%c`, для `*`-width).
    Int32(i32),
    /// `long long` / `int64_t` (для `%lld`, `%jd`, `%I64d`).
    Int64(i64),
    /// `unsigned int` (для `%u/%x` без `ll`).
    UInt32(u32),
    /// `unsigned long long` (для `%llu/%llx`).
    UInt64(u64),
    /// `double` (для `%f/%e/%g/%a` и т.д.; `float` в C всё равно
    /// промоутится в `double`).
    Float(f64),
    /// Символ для `%c` (также коэрсится в целое).
    Char(char),
    /// Строка для `%s`; `None` печатается как `"null"` (как NULL в C).
    Str(Option<&'a str>),
    /// Указатель для `%p` (адрес как число; у нас 64-бит).
    Ptr(u64),
    /// Целое для `%n`: записывает текущую позицию (would-be счётчик sink).
    N(&'a Cell<i32>),
}

impl From<i32> for FmtArg<'_> {
    fn from(v: i32) -> Self {
        FmtArg::Int32(v)
    }
}
impl From<i64> for FmtArg<'_> {
    fn from(v: i64) -> Self {
        FmtArg::Int64(v)
    }
}
impl From<u32> for FmtArg<'_> {
    fn from(v: u32) -> Self {
        FmtArg::UInt32(v)
    }
}
impl From<u64> for FmtArg<'_> {
    fn from(v: u64) -> Self {
        FmtArg::UInt64(v)
    }
}
impl From<f64> for FmtArg<'_> {
    fn from(v: f64) -> Self {
        FmtArg::Float(v)
    }
}
impl From<char> for FmtArg<'_> {
    fn from(v: char) -> Self {
        FmtArg::Char(v)
    }
}
impl<'a> From<&'a str> for FmtArg<'a> {
    fn from(v: &'a str) -> Self {
        FmtArg::Str(Some(v))
    }
}
impl<'a> From<Option<&'a str>> for FmtArg<'a> {
    fn from(v: Option<&'a str>) -> Self {
        FmtArg::Str(v)
    }
}

fn coerce_i64(a: Option<&FmtArg>) -> i64 {
    match a {
        Some(FmtArg::Int32(v)) => *v as i64,
        Some(FmtArg::Int64(v)) => *v,
        Some(FmtArg::UInt32(v)) => *v as i64,
        Some(FmtArg::UInt64(v)) => *v as i64,
        Some(FmtArg::Float(v)) => *v as i64,
        Some(FmtArg::Char(c)) => *c as i64,
        Some(FmtArg::Ptr(p)) => *p as i64,
        _ => 0,
    }
}

fn coerce_u64(a: Option<&FmtArg>) -> u64 {
    match a {
        Some(FmtArg::Int32(v)) => *v as u32 as u64,
        Some(FmtArg::Int64(v)) => *v as u64,
        Some(FmtArg::UInt32(v)) => *v as u64,
        Some(FmtArg::UInt64(v)) => *v,
        Some(FmtArg::Float(v)) => *v as u64,
        Some(FmtArg::Char(c)) => *c as u64,
        Some(FmtArg::Ptr(p)) => *p,
        _ => 0,
    }
}

fn coerce_f64(a: Option<&FmtArg>) -> f64 {
    match a {
        Some(FmtArg::Float(v)) => *v,
        Some(FmtArg::Int32(v)) => *v as f64,
        Some(FmtArg::Int64(v)) => *v as f64,
        Some(FmtArg::UInt32(v)) => *v as f64,
        Some(FmtArg::UInt64(v)) => *v as f64,
        Some(FmtArg::Char(c)) => *c as u32 as f64,
        Some(FmtArg::Ptr(p)) => *p as f64,
        _ => 0.0,
    }
}

/// Знаковое значение с учётом INTMAX: без него — усечение до i32, как
/// `va_arg(va, int32)` в оригинале.
fn get_signed(a: Option<&FmtArg>, intmax: bool) -> i64 {
    let v = coerce_i64(a);
    if intmax {
        v
    } else {
        v as i32 as i64
    }
}

fn get_unsigned(a: Option<&FmtArg>, intmax: bool) -> u64 {
    let v = coerce_u64(a);
    if intmax {
        v
    } else {
        v as u32 as u64
    }
}

fn apply_half_width(fl: u32, mut n: u64) -> u64 {
    if fl & HALFHALFWIDTH != 0 {
        n &= 0xFF;
    } else if fl & HALFWIDTH != 0 {
        n &= 0xFFFF;
    }
    n
}

// =====================================================================
// Float: таблицы и double-double арифметика (1:1 с оригиналом)
// =====================================================================

#[allow(clippy::approx_constant)]
const BOT: [f64; 23] = [
    1e+000, 1e+001, 1e+002, 1e+003, 1e+004, 1e+005, 1e+006, 1e+007, 1e+008, 1e+009, 1e+010,
    1e+011, 1e+012, 1e+013, 1e+014, 1e+015, 1e+016, 1e+017, 1e+018, 1e+019, 1e+020, 1e+021,
    1e+022,
];
const NEGBOT: [f64; 22] = [
    1e-001, 1e-002, 1e-003, 1e-004, 1e-005, 1e-006, 1e-007, 1e-008, 1e-009, 1e-010, 1e-011,
    1e-012, 1e-013, 1e-014, 1e-015, 1e-016, 1e-017, 1e-018, 1e-019, 1e-020, 1e-021, 1e-022,
];
const NEGBOTERR: [f64; 22] = [
    -5.551115123125783e-018,
    -2.0816681711721684e-019,
    -2.0816681711721686e-020,
    -4.7921736023859299e-021,
    -8.1803053914031305e-022,
    4.5251888174113741e-023,
    4.5251888174113739e-024,
    -2.0922560830128471e-025,
    -6.2281591457779853e-026,
    -3.6432197315497743e-027,
    6.0503030718060191e-028,
    2.0113352370744385e-029,
    -3.0373745563400371e-030,
    1.1806906454401013e-032,
    -7.7705399876661076e-032,
    2.0902213275965398e-033,
    -7.1542424054621921e-034,
    -7.1542424054621926e-035,
    2.4754073164739869e-036,
    5.4846728545790429e-037,
    9.2462547772103625e-038,
    -4.8596774326570872e-039,
];
const TOP: [f64; 13] = [
    1e+023, 1e+046, 1e+069, 1e+092, 1e+115, 1e+138, 1e+161, 1e+184, 1e+207, 1e+230, 1e+253,
    1e+276, 1e+299,
];
const NEGTOP: [f64; 13] = [
    1e-023, 1e-046, 1e-069, 1e-092, 1e-115, 1e-138, 1e-161, 1e-184, 1e-207, 1e-230, 1e-253,
    1e-276, 1e-299,
];
const TOPERR: [f64; 13] = [
    8388608.0,
    6.8601809640529717e+028,
    -7.253143638152921e+052,
    -4.3377296974619174e+075,
    -1.5559416129466825e+098,
    -3.2841562489204913e+121,
    -3.7745893248228135e+144,
    -1.7356668416969134e+167,
    -3.8893577551088374e+190,
    -9.9566444326005119e+213,
    6.3641293062232429e+236,
    -5.2069140800249813e+259,
    -5.2504760255204387e+282,
];
const NEGTOPERR: [f64; 13] = [
    3.9565301985100693e-040,
    -2.299904345391321e-063,
    3.6506201437945798e-086,
    1.1875228833981544e-109,
    -5.0644902316928607e-132,
    -6.7156837247865426e-155,
    -2.812077463003139e-178,
    -5.7778912386589953e-201,
    7.4997100559334532e-224,
    -4.6439668915134491e-247,
    -6.3691100762962136e-270,
    -9.436808465446358e-293,
    8.0970921678014997e-317,
];

const POWTEN: [u64; 20] = [
    1,
    10,
    100,
    1000,
    10000,
    100000,
    1000000,
    10000000,
    100000000,
    1000000000,
    10000000000,
    100000000000,
    1000000000000,
    10000000000000,
    100000000000000,
    1000000000000000,
    10000000000000000,
    100000000000000000,
    1000000000000000000,
    10000000000000000000,
];
const TENTO19TH: u64 = 1000000000000000000;

/// `stbsp__ddmulthi`: произведение double×double в double-double,
/// разрезанием мантиссы на 27 бит (`bt &= (~0)<<27`).
fn dd_mul_hi(xh: f64, yh: f64) -> (f64, f64) {
    let oh = xh * yh;
    let ahi = f64::from_bits(xh.to_bits() & (!0u64 << 27));
    let alo = xh - ahi;
    let bhi = f64::from_bits(yh.to_bits() & (!0u64 << 27));
    let blo = yh - bhi;
    let ol = ((ahi * bhi - oh) + ahi * blo + alo * bhi) + alo * blo;
    (oh, ol)
}

/// `stbsp__ddrenorm`: перенормировка пары (oh, ol).
fn dd_renorm(oh: f64, ol: f64) -> (f64, f64) {
    let s = oh + ol;
    let ol = ol - (s - oh);
    (s, ol)
}

/// `stbsp__ddtoS64`: double-double → i64 с коррекцией остатком.
/// В C макрос ошибочно ссылается на внешнюю `ph` вместо параметра `xh`;
/// здесь параметр используется правильно (поведение то же при вызовах из
/// `real_to_str`, где переменная и зовётся `ph`).
fn dd_to_s64(xh: f64, xl: f64) -> i64 {
    let mut ob = xh as i64;
    let vh = ob as f64;
    let ahi = xh - vh;
    let t = ahi - xh;
    let alo = (xh - (ahi - t)) - (vh + t);
    ob += (ahi + alo + xl) as i64;
    ob
}

/// `stbsp__raise_to_power10`: `d * 10^power` в double-double.
/// `power` в реальных вызовах — в диапазоне примерно [-290, 341].
/// Индексы таблиц клампятся к последним валидным: в C при недостижимых
/// здесь power выход за таблицы был бы UB-чтением.
pub fn raise_to_power10(d: f64, power: i32) -> (f64, f64) {
    let (mut ph, mut pl);
    if (0..=22).contains(&power) {
        let r = dd_mul_hi(d, BOT[power as usize]);
        ph = r.0;
        pl = r.1;
    } else {
        let mut e = power;
        if power < 0 {
            e = -e;
        }
        let mut et = (e * 0x2c9) >> 14; /* %23 */
        if et > 13 {
            et = 13;
        }
        let mut eb = e - (et * 23);

        ph = d;
        pl = 0.0;
        if power < 0 {
            if eb != 0 {
                eb -= 1;
                let idx = (eb as usize).min(NEGBOT.len() - 1);
                let (h, l) = dd_mul_hi(d, NEGBOT[idx]);
                ph = h;
                pl = l + d * NEGBOTERR[idx]; // ddmultlos(ph,pl,d,negboterr[eb])
            }
            if et != 0 {
                let r = dd_renorm(ph, pl);
                ph = r.0;
                pl = r.1;
                et -= 1;
                let idx = (et as usize).min(NEGTOP.len() - 1);
                let (p2h, mut p2l) = dd_mul_hi(ph, NEGTOP[idx]);
                // ddmultlo: ol += xh*yl + xl*yh (старые ph/pl)
                p2l += ph * NEGTOPERR[idx] + pl * NEGTOP[idx];
                ph = p2h;
                pl = p2l;
            }
        } else {
            if eb != 0 {
                let mut e2 = eb;
                if eb > 22 {
                    eb = 22;
                }
                e2 -= eb;
                let idx = (eb as usize).min(BOT.len() - 1);
                let (h, l) = dd_mul_hi(d, BOT[idx]);
                ph = h;
                pl = l;
                if e2 != 0 {
                    let r = dd_renorm(ph, pl);
                    ph = r.0;
                    pl = r.1;
                    let idx2 = (e2 as usize).min(BOT.len() - 1);
                    let (p2h, mut p2l) = dd_mul_hi(ph, BOT[idx2]);
                    p2l += BOT[idx2] * pl; // ddmultlos(p2h,p2l,bot[e],pl)
                    ph = p2h;
                    pl = p2l;
                }
            }
            if et != 0 {
                let r = dd_renorm(ph, pl);
                ph = r.0;
                pl = r.1;
                et -= 1;
                let idx = (et as usize).min(TOP.len() - 1);
                let (p2h, mut p2l) = dd_mul_hi(ph, TOP[idx]);
                p2l += ph * TOPERR[idx] + pl * TOP[idx];
                ph = p2h;
                pl = p2l;
            }
        }
    }
    dd_renorm(ph, pl)
}

/// `stbsp__real_to_parts`: (дробная мантисса без скрытого бита, экспонента,
/// знак) разрезанием битов `f64`: `bits & ((1<<52)-1)`,
/// `((bits>>52)&2047)-1023`, `bits>>63`.
pub fn real_to_parts(value: f64) -> (u64, i32, i32) {
    let b = value.to_bits();
    let bits = b & (((1u64) << 52) - 1);
    let expo = (((b >> 52) & 2047) as i32) - 1023;
    let neg = (b >> 63) as i32;
    (bits, expo, neg)
}

/// Результат `stbsp__real_to_str`.
#[derive(Debug, Clone, PartialEq)]
pub struct RealToStr {
    /// Цифры значимой части (или `"Inf"`/`"NaN"` при `decimal_pos == SPECIAL`,
    /// или `"0"` для нуля). Пробелов/точки здесь нет.
    pub digits: String,
    /// Позиция десятичной точки: `value ≈ 0.digits * 10^decimal_pos`
    /// в нотации оригинала (точка после `decimal_pos` цифр), либо [`SPECIAL`].
    pub decimal_pos: i32,
    /// Знак исходного значения.
    pub negative: bool,
}

/// `stbsp__real_to_str`: значащие десятичные цифры значения.
///
/// `frac_digits` — как в оригинале: обычно абсолютное число цифр после
/// точки; с битом `0x8000_0000` — число значащих цифр с первой значимой
/// (режимы `%e`/`%g`).
pub fn real_to_str(value: f64, frac_digits_in: u32) -> RealToStr {
    let bits_u = value.to_bits();
    let mut expo = ((bits_u >> 52) & 2047) as i32;
    let ng = (bits_u >> 63) != 0;
    let mut d = value;
    if ng {
        d = -d;
    }

    if expo == 2047 {
        // NaN или Inf
        let s = if bits_u & (((1u64) << 52) - 1) != 0 {
            "NaN"
        } else {
            "Inf"
        };
        return RealToStr {
            digits: s.to_string(),
            decimal_pos: SPECIAL,
            negative: ng,
        };
    }

    if expo == 0 {
        if (bits_u << 1) == 0 {
            return RealToStr {
                digits: "0".to_string(),
                decimal_pos: 1,
                negative: ng,
            };
        }
        // денормал: найти правильную экспоненту
        let mut v: u64 = 1 << 51;
        while bits_u & v == 0 {
            expo -= 1;
            v >>= 1;
        }
    }

    // десятичная экспонента + биты значения (double-double, ~105 бит точности)
    let mut tens = expo - 1023;
    tens = if tens < 0 {
        (tens * 617) / 2048
    } else {
        ((tens * 1233) / 4096) + 1
    };
    let (ph, pl) = raise_to_power10(d, 18 - tens);
    let mut bits: i64 = dd_to_s64(ph, pl);
    if (bits as u64) >= TENTO19TH {
        tens += 1;
    }

    // округление в целочисленном домене
    let frac_digits: i32 = if frac_digits_in & 0x8000_0000 != 0 {
        ((frac_digits_in & 0x07ff_ffff) as i32) + 1
    } else {
        tens + (frac_digits_in as i32)
    };
    if frac_digits < 24 {
        let mut dg: u32 = 1;
        if (bits as u64) >= POWTEN[9] {
            dg = 10;
        }
        let mut noround = false;
        loop {
            if dg >= 20 {
                noround = true;
                break;
            }
            if (bits as u64) < POWTEN[dg as usize] {
                break;
            }
            dg += 1;
            if dg == 20 {
                noround = true;
                break;
            }
        }
        if !noround && frac_digits < dg as i32 {
            let e = dg as i32 - frac_digits;
            // В C: `if ((u32)e >= 24) goto noround;` — а e в 20..24 читал бы
            // powten за границей; здесь безопасный гард e < 20.
            if e >= 0 && e < 20 {
                let r = POWTEN[e as usize] as i64;
                bits += r / 2;
                if (bits as u64) >= POWTEN[dg as usize] {
                    tens += 1;
                }
                bits /= r;
            }
        }
    }

    // убрать длинные хвосты нулей
    if bits != 0 {
        let mut donez = false;
        loop {
            if bits >= 0 && (bits as u64) <= 0xffff_ffff {
                break;
            }
            if bits % 1000 != 0 {
                donez = true; // goto donez
                break;
            }
            bits /= 1000;
        }
        if !donez {
            let mut n = bits as u32;
            while n != 0 && n % 1000 == 0 {
                n /= 1000;
            }
            bits = n as i64;
        }
    }

    // в строку чанками по 1e8 (как в оригинале; `bits==0` даёт пустую
    // строку, как `len=0` в C)
    let digits = u64_to_decimal_chunk(bits as u64);
    RealToStr {
        digits,
        decimal_pos: tens,
        negative: ng,
    }
}

/// Каноническая десятичная строка u64 чанками по 1e8 (порт цикла из
/// `real_to_str`/десятичного `%d`; пара цифр — через `n%100`).
fn u64_to_decimal_chunk(mut bits: u64) -> String {
    if bits == 0 {
        return String::new();
    }
    let mut rev: Vec<char> = Vec::new();
    loop {
        let chunk_start = rev.len();
        let mut n: u32;
        if bits >= 100_000_000 {
            n = (bits % 100_000_000) as u32;
            bits /= 100_000_000;
        } else {
            n = bits as u32;
            bits = 0;
        }
        while n != 0 {
            // digitpair[(n%100)*2] в оригинале; арифметика эквивалентна
            rev.push(char::from_digit(n % 10, 10).unwrap());
            n /= 10;
        }
        if bits == 0 {
            break;
        }
        while rev.len() - chunk_start < 8 {
            rev.push('0');
        }
    }
    rev.iter().rev().collect()
}

fn u64_to_decimal(n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    u64_to_decimal_chunk(n)
}

// =====================================================================
// Вспомогательное для форматирования
// =====================================================================

fn text_len(s: &str) -> i32 {
    s.chars().count() as i32
}

fn lead_sign(fl: u32) -> String {
    if fl & NEGATIVE != 0 {
        "-".to_string()
    } else if fl & LEADINGSPACE != 0 {
        " ".to_string()
    } else if fl & LEADINGPLUS != 0 {
        "+".to_string()
    } else {
        String::new()
    }
}

/// Вставить `comma` каждые `group` цифр справа (флаг `'`, STBSP__TRIPLET_COMMA).
fn insert_commas(digits: &str, group: usize, comma: char) -> String {
    if group == 0 {
        return digits.to_string();
    }
    let mut rev: Vec<char> = Vec::new();
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % group == 0 {
            rev.push(comma);
        }
        rev.push(c);
    }
    rev.iter().rev().collect()
}

fn char_at(s: &str, idx: i32) -> char {
    if idx < 0 {
        return '0';
    }
    s.chars().nth(idx as usize).unwrap_or('0')
}

/// Блок `scopy:` оригинала: ширина/точность/ведущий знак/нули/тело/хвосты
/// (единая точка печати lead/body/tail).
///
/// `cs` — как в C: младшие 24 бита — длина тела для подсчёта запятых,
/// старший байт — «tens» (период группировки, обычно 3).
fn emit_padded_full<S: CharSink>(
    sink: &mut S,
    fl_in: u32,
    fw_in: i32,
    pr_in: i32,
    tz_in: i32,
    lead: &str,
    body: &str,
    tail: &str,
    cs: u32,
    comma: char,
) {
    let mut fl = fl_in;
    let mut fw = fw_in;
    let mut pr = pr_in;
    let l = text_len(body);
    if pr < l {
        pr = l;
    }
    let n = pr + text_len(lead) + text_len(tail) + tz_in;
    if fw < n {
        fw = n;
    }
    fw -= n;
    pr -= l;

    if fl & LEFTJUST == 0 {
        if fl & LEADINGZERO != 0 {
            if fw > pr {
                pr = fw;
            }
            fw = 0;
        } else {
            fl &= !TRIPLET_COMMA;
        }
    }

    let mut lead_printed = false;
    if fw + pr != 0 {
        if fl & LEFTJUST == 0 {
            let mut i = fw;
            while i > 0 {
                sink.push_char(' ');
                i -= 1;
            }
            fw = 0;
        }
        for c in lead.chars() {
            sink.push_char(c);
        }
        lead_printed = true;
        let c_tens = cs >> 24;
        let cs_len = cs & 0x00ff_ffff;
        let mut counter: u32 = if fl & TRIPLET_COMMA != 0 {
            c_tens.wrapping_sub(((pr as u32).wrapping_add(cs_len)) % (c_tens.wrapping_add(1)))
        } else {
            0
        };
        let mut i = pr;
        while i > 0 {
            if fl & TRIPLET_COMMA != 0 && counter == c_tens {
                counter = 0;
                sink.push_char(comma);
            } else {
                sink.push_char('0');
                counter += 1;
            }
            i -= 1;
        }
    }

    if !lead_printed {
        for c in lead.chars() {
            sink.push_char(c);
        }
    }
    for c in body.chars() {
        sink.push_char(c);
    }
    let mut t = tz_in;
    while t > 0 {
        sink.push_char('0');
        t -= 1;
    }
    for c in tail.chars() {
        sink.push_char(c);
    }
    if fl & LEFTJUST != 0 && fw > 0 {
        let mut i = fw;
        while i > 0 {
            sink.push_char(' ');
            i -= 1;
        }
    }
}

// =====================================================================
// Построение тел float-конверсий (doexpfromg / dofloatfromg из оригинала)
// =====================================================================

struct BuiltFloat {
    lead: String,
    body: String,
    tail: String,
    tz: i32,
    cs: u32,
}

/// `doexpfromg`: `%e`/`%E` (и `%g` в exp-режиме). `sn` — цифры из
/// `real_to_str`, `dp` — его `decimal_pos`, `pr` — цифры после точки.
fn build_exp(fl: u32, pr: i32, sn: &str, dp_in: i32, exp_char: char, period: char) -> BuiltFloat {
    let lead = lead_sign(fl);
    if dp_in == SPECIAL {
        return BuiltFloat {
            lead,
            body: sn.to_string(),
            tail: String::new(),
            tz: 0,
            cs: 0,
        };
    }
    let mut body = String::new();
    body.push(char_at(sn, 0));
    if pr > 0 {
        body.push(period);
    }
    let mut l = text_len(sn);
    if l - 1 > pr {
        l = pr + 1;
    }
    let mut n = 1;
    while n < l {
        body.push(char_at(sn, n));
        n += 1;
    }
    let tz = if pr - (l - 1) > 0 { pr - (l - 1) } else { 0 };
    let mut dp = dp_in - 1;
    let sign = if dp < 0 {
        dp = -dp;
        '-'
    } else {
        '+'
    };
    // минимум две цифры экспоненты (n=4 при dp<100, n=5 иначе — в C)
    let tail = if dp >= 100 {
        format!("{}{}{}", exp_char, sign, dp)
    } else {
        format!("{}{}{:02}", exp_char, sign, dp)
    };
    BuiltFloat {
        lead,
        body,
        tail,
        tz,
        cs: 1 + (3 << 24),
    }
}

/// Metric-хвост (`%$...`): пробел (если не `%_`), суффикс SI `_kMGT` /
/// 1024 `_KMGT` + `i` для KiB-стиля без JEDEC. Счётчик ступеней —
/// биты 24+ флага `fl` (как `fl>>24` в оригинале).
fn metric_tail(fl: u32) -> String {
    if fl & METRIC_SUFFIX == 0 {
        return String::new();
    }
    let mut t = String::new();
    if fl & METRIC_NOSPACE == 0 {
        t.push(' ');
    }
    let cnt = (fl >> 24) as usize;
    if cnt != 0 {
        let table: &[char] = if fl & METRIC_1024 != 0 {
            &['_', 'K', 'M', 'G', 'T']
        } else {
            &['_', 'k', 'M', 'G', 'T']
        };
        let c = table.get(cnt).copied().unwrap_or('_');
        t.push(c);
        if fl & METRIC_1024 != 0 && fl & METRIC_JEDEC == 0 {
            t.push('i');
        }
    }
    t
}

/// `dofloatfromg` + metric-хвост: `%f` (и `%g` в float-режиме, и `%d` с `$`).
/// `pr` — цифры после точки.
fn build_float(
    fl: u32,
    pr: i32,
    sn: &str,
    dp: i32,
    period: char,
    comma: char,
) -> BuiltFloat {
    let lead = lead_sign(fl);
    if dp == SPECIAL {
        return BuiltFloat {
            lead,
            body: sn.to_string(),
            tail: String::new(),
            tz: 0,
            cs: 0,
        };
    }
    let triplet = fl & TRIPLET_COMMA != 0;
    let l_sn = text_len(sn);
    let mut body = String::new();
    let mut tz: i32 = 0;
    let cs: u32;

    if dp <= 0 {
        body.push('0');
        if pr > 0 {
            body.push(period);
        }
        let mut n = -dp;
        if n > pr {
            n = pr;
        }
        let mut i = n;
        while i > 0 {
            body.push('0');
            i -= 1;
        }
        let mut l = l_sn;
        if l + n > pr {
            l = pr - n;
        }
        let mut idx = 0;
        while idx < l {
            body.push(char_at(sn, idx));
            idx += 1;
        }
        tz = pr - (n + l);
        if tz < 0 {
            tz = 0;
        }
        cs = 1 + (3 << 24);
    } else {
        let mut cs_cnt: u32 = if triplet {
            (600u32.wrapping_sub(dp as u32)) % 3
        } else {
            0
        };
        if dp >= l_sn {
            // xxxx000*000.0
            if l_sn == 0 {
                body.push('0');
                let mut rem = dp - 1;
                while rem > 0 {
                    if triplet {
                        cs_cnt += 1;
                        if cs_cnt == 4 {
                            cs_cnt = 0;
                            body.push(comma);
                            continue;
                        }
                    }
                    body.push('0');
                    rem -= 1;
                }
            } else {
                let mut n: i32 = 0;
                loop {
                    if triplet {
                        cs_cnt += 1;
                        if cs_cnt == 4 {
                            cs_cnt = 0;
                            body.push(comma);
                            continue;
                        }
                    }
                    body.push(char_at(sn, n));
                    n += 1;
                    if n >= l_sn {
                        break;
                    }
                }
                if n < dp {
                    let mut rem = dp - n;
                    while rem > 0 {
                        if triplet {
                            cs_cnt += 1;
                            if cs_cnt == 4 {
                                cs_cnt = 0;
                                body.push(comma);
                                continue;
                            }
                        }
                        body.push('0');
                        rem -= 1;
                    }
                }
            }
            cs = (text_len(&body) as u32) + (3 << 24);
            if pr > 0 {
                body.push(period);
                tz = pr;
            }
        } else {
            // xxxxx.xxxx000*000
            let mut n: i32 = 0;
            loop {
                if triplet {
                    cs_cnt += 1;
                    if cs_cnt == 4 {
                        cs_cnt = 0;
                        body.push(comma);
                        continue;
                    }
                }
                body.push(char_at(sn, n));
                n += 1;
                if n >= dp {
                    break;
                }
            }
            cs = (text_len(&body) as u32) + (3 << 24);
            if pr > 0 {
                body.push(period);
            }
            let mut l = l_sn;
            if l - dp > pr {
                l = pr + dp;
            }
            while n < l {
                body.push(char_at(sn, n));
                n += 1;
            }
            tz = pr - (l - dp);
            if tz < 0 {
                tz = 0;
            }
        }
    }
    let tail = metric_tail(fl);
    BuiltFloat {
        lead,
        body,
        tail,
        tz,
        cs,
    }
}

// =====================================================================
// Ядро: vsprintfcb
// =====================================================================

struct ArgCursor<'a, 'b> {
    args: &'b [FmtArg<'a>],
    idx: usize,
}

impl<'a, 'b> ArgCursor<'a, 'b> {
    fn next(&mut self) -> Option<&'b FmtArg<'a>> {
        let r = self.args.get(self.idx);
        if r.is_some() {
            self.idx += 1;
        }
        r
    }
}

/// Ядро форматирования в sink с явной конфигурацией.
/// Возвращает would-be длину (число символов, отправленных в sink).
pub fn format_into_with_config<S: CharSink>(
    sink: &mut S,
    fmt: &str,
    args: &[FmtArg],
    config: &FormatConfig,
) -> usize {
    let start_count = sink.written();
    let chars: Vec<char> = fmt.chars().collect();
    let mut cur = ArgCursor { args, idx: 0 };
    let mut i: usize = 0;

    while i < chars.len() {
        if chars[i] != '%' {
            sink.push_char(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            // '%' в конце строки: в C это чтение за NUL; здесь — буквально '%'
            sink.push_char('%');
            break;
        }

        let mut fl: u32 = 0;
        let mut fw: i32 = 0;
        let mut pr: i32 = -1;
        let mut tz: i32 = 0;

        // флаги
        loop {
            if i >= chars.len() {
                break;
            }
            match chars[i] {
                '-' => {
                    fl |= LEFTJUST;
                    i += 1;
                }
                '+' => {
                    fl |= LEADINGPLUS;
                    i += 1;
                }
                ' ' => {
                    fl |= LEADINGSPACE;
                    i += 1;
                }
                '#' => {
                    fl |= LEADING_0X;
                    i += 1;
                }
                '\'' => {
                    fl |= TRIPLET_COMMA;
                    i += 1;
                }
                '$' => {
                    if fl & METRIC_SUFFIX != 0 {
                        if fl & METRIC_1024 != 0 {
                            fl |= METRIC_JEDEC;
                        } else {
                            fl |= METRIC_1024;
                        }
                    } else {
                        fl |= METRIC_SUFFIX;
                    }
                    i += 1;
                }
                '_' => {
                    fl |= METRIC_NOSPACE;
                    i += 1;
                }
                '0' => {
                    fl |= LEADINGZERO;
                    i += 1;
                    break; // flags_done в оригинале
                }
                _ => break,
            }
        }

        // ширина
        if i < chars.len() && chars[i] == '*' {
            let a = cur.next();
            fw = coerce_i64(a) as u32 as i32;
            i += 1;
        } else {
            while i < chars.len() && chars[i].is_ascii_digit() {
                fw = fw.wrapping_mul(10).wrapping_add(chars[i] as i32 - '0' as i32);
                i += 1;
            }
        }
        // точность
        if i < chars.len() && chars[i] == '.' {
            i += 1;
            if i < chars.len() && chars[i] == '*' {
                let a = cur.next();
                pr = coerce_i64(a) as u32 as i32;
                i += 1;
            } else {
                pr = 0;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    pr = pr.wrapping_mul(10).wrapping_add(chars[i] as i32 - '0' as i32);
                    i += 1;
                }
            }
        }

        // модификаторы длины
        if i < chars.len() {
            match chars[i] {
                'h' => {
                    fl |= HALFWIDTH;
                    i += 1;
                    if i < chars.len() && chars[i] == 'h' {
                        fl |= HALFHALFWIDTH;
                        i += 1;
                    }
                }
                'l' => {
                    i += 1;
                    if i < chars.len() && chars[i] == 'l' {
                        fl |= INTMAX;
                        i += 1;
                    }
                }
                'j' => {
                    fl |= INTMAX;
                    i += 1;
                }
                'z' | 't' => {
                    if cfg!(target_pointer_width = "64") {
                        fl |= INTMAX;
                    }
                    i += 1;
                }
                'I' => {
                    if i + 2 < chars.len() && chars[i + 1] == '6' && chars[i + 2] == '4' {
                        fl |= INTMAX;
                        i += 3;
                    } else if i + 2 < chars.len() && chars[i + 1] == '3' && chars[i + 2] == '2' {
                        i += 3;
                    } else {
                        if cfg!(target_pointer_width = "64") {
                            fl |= INTMAX;
                        }
                        i += 1;
                    }
                }
                _ => {}
            }
        }

        if i >= chars.len() {
            sink.push_char('%');
            break;
        }
        let conv = chars[i];
        i += 1;

        match conv {
            's' => {
                let a = cur.next();
                let mut s_owned: String = match a {
                    Some(FmtArg::Str(Some(s))) => s.to_string(),
                    _ => "null".to_string(),
                };
                if pr >= 0 {
                    // кламп по байтам как в C, но на границу символа вниз
                    let byte_len = s_owned.len();
                    let want = (pr as usize).min(byte_len);
                    let mut cut = want;
                    while cut > 0 && !s_owned.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    s_owned.truncate(cut);
                }
                emit_padded_full(sink, fl, fw, 0, 0, "", &s_owned, "", 0, config.comma);
            }
            'c' => {
                let a = cur.next();
                let c = match a {
                    Some(FmtArg::Char(c)) => *c,
                    other => (coerce_i64(other) as u8) as char,
                };
                let body = c.to_string();
                emit_padded_full(sink, fl, fw, 0, 0, "", &body, "", 0, config.comma);
            }
            'n' => {
                let a = cur.next();
                if let Some(FmtArg::N(cell)) = a {
                    cell.set(sink.written() as i32);
                }
            }
            'a' | 'A' => {
                let upper = conv == 'A';
                let a = cur.next();
                let fv = coerce_f64(a);
                if pr == -1 {
                    pr = 6;
                }
                let (mut n64, mut dp, neg) = real_to_parts(fv);
                if neg != 0 {
                    fl |= NEGATIVE;
                }
                let hex: &[u8] = if upper {
                    b"0123456789ABCDEF"
                } else {
                    b"0123456789abcdef"
                };
                let mut lead = lead_sign(fl);
                if dp == -1023 {
                    dp = if n64 != 0 { -1022 } else { 0 };
                } else {
                    n64 |= 1u64 << 52;
                }
                n64 <<= 8; // (64-56)
                if pr < 15 {
                    n64 = n64.wrapping_add(((8u64) << 56) >> ((pr.max(0) as u32) * 4));
                }
                lead.push('0');
                // в оригинале 'x' всегда маленький, даже для %A (цифры и P — большие)
                lead.push('x');
                let mut body = String::new();
                body.push(hex[((n64 >> 60) & 15) as usize] as char);
                n64 <<= 4;
                if pr > 0 {
                    body.push(config.period);
                }
                let mut n = pr;
                if n > 13 {
                    n = 13;
                }
                tz = if pr > n { pr - n } else { 0 };
                let mut k = n;
                while k > 0 {
                    body.push(hex[((n64 >> 60) & 15) as usize] as char);
                    n64 <<= 4;
                    k -= 1;
                }
                let dp_abs = dp.abs();
                // C: tail длиной n=3 при dp<10 (минимум 1 цифра), без паддинга
                let tail = format!(
                    "{}{}{}",
                    if upper { 'P' } else { 'p' },
                    if dp < 0 { '-' } else { '+' },
                    dp_abs
                );
                emit_padded_full(
                    sink,
                    fl,
                    fw,
                    0,
                    tz,
                    &lead,
                    &body,
                    &tail,
                    1 + (3 << 24),
                    config.comma,
                );
            }
            'g' | 'G' => {
                let upper = conv == 'G';
                let a = cur.next();
                let fv = coerce_f64(a);
                if pr == -1 {
                    pr = 6;
                } else if pr == 0 {
                    pr = 1;
                }
                let n_orig = pr;
                let r = real_to_str(fv, ((pr - 1) as u32) | 0x8000_0000);
                if r.negative {
                    fl |= NEGATIVE;
                }
                let sn_full = r.digits.clone();
                let dp = r.decimal_pos;
                let mut l = text_len(&sn_full);
                if l > pr {
                    l = pr;
                }
                while l > 1 && pr != 0 && char_at(&sn_full, l - 1) == '0' {
                    pr -= 1;
                    l -= 1;
                }
                let sn: String = sn_full.chars().take(l.max(0) as usize).collect();
                if dp <= -4 || dp > n_orig {
                    let mut pr_e = pr;
                    if pr_e > l {
                        pr_e = l - 1;
                    } else if pr_e != 0 {
                        pr_e -= 1;
                    }
                    let b = build_exp(fl, pr_e, &sn, dp, if upper { 'E' } else { 'e' }, config.period);
                    emit_padded_full(sink, fl, fw, 0, b.tz, &b.lead, &b.body, &b.tail, b.cs, config.comma);
                } else {
                    let pr_f = if dp > 0 {
                        if dp < l {
                            l - dp
                        } else {
                            0
                        }
                    } else {
                        -dp + if pr > l { l } else { pr }
                    };
                    let b = build_float(fl, pr_f, &sn, dp, config.period, config.comma);
                    emit_padded_full(sink, fl, fw, 0, b.tz, &b.lead, &b.body, &b.tail, b.cs, config.comma);
                }
            }
            'e' | 'E' => {
                let upper = conv == 'E';
                let a = cur.next();
                let fv = coerce_f64(a);
                if pr == -1 {
                    pr = 6;
                }
                let r = real_to_str(fv, (pr as u32) | 0x8000_0000);
                if r.negative {
                    fl |= NEGATIVE;
                }
                let b = build_exp(fl, pr, &r.digits, r.decimal_pos, if upper { 'E' } else { 'e' }, config.period);
                emit_padded_full(sink, fl, fw, 0, b.tz, &b.lead, &b.body, &b.tail, b.cs, config.comma);
            }
            'f' => {
                let a = cur.next();
                let fv = coerce_f64(a);
                emit_float_f(sink, &mut fl, fw, pr, fv, config);
            }
            'F' => {
                // В оригинале 'F' не поддержан: default-ветка копирует 'F'.
                emit_padded_full(sink, 0, 0, 0, 0, "", "F", "", 0, config.comma);
            }
            'b' | 'B' | 'o' | 'x' | 'X' | 'p' => {
                let (shift, tens): (u32, u32) = match conv {
                    'b' | 'B' => (1, 8),
                    'o' => (3, 3),
                    _ => (4, 4),
                };
                let upper = matches!(conv, 'B' | 'X' | 'p');
                if conv == 'p' {
                    if cfg!(target_pointer_width = "64") {
                        fl |= INTMAX;
                    }
                    pr = 16; // sizeof(void*)*2 на 64-бит
                    fl &= !LEADINGZERO;
                }
                let a = cur.next();
                let intmax = fl & INTMAX != 0;
                let mut n64 = get_unsigned(a, intmax);
                n64 = apply_half_width(fl, n64);

                let hex: &[u8] = if upper {
                    b"0123456789ABCDEF"
                } else {
                    b"0123456789abcdef"
                };
                let mut lead = String::new();
                if fl & LEADING_0X != 0 {
                    match conv {
                        'b' => lead.push_str(if upper { "0B" } else { "0b" }),
                        'o' => lead.push('0'),
                        _ => lead.push_str(if upper { "0X" } else { "0x" }),
                    }
                }
                if n64 == 0 {
                    lead.clear();
                    if pr == 0 {
                        emit_padded_full(sink, fl, fw, 0, 0, "", "", "", tens << 24, config.comma);
                        continue;
                    }
                }
                // минимальные цифры
                let mask: u64 = if shift >= 64 { u64::MAX } else { (1u64 << shift) - 1 };
                let mut digits_rev: Vec<char> = Vec::new();
                let mut v = n64;
                if v == 0 {
                    digits_rev.push('0');
                } else {
                    while v != 0 {
                        digits_rev.push(hex[(v & mask) as usize] as char);
                        v >>= shift;
                    }
                }
                let mut digits: String = digits_rev.iter().rev().collect();
                // дополнить до точности нулями (как цикл конверсии в C)
                if pr > text_len(&digits) {
                    let pad = (pr - text_len(&digits)) as usize;
                    let mut p = "0".repeat(pad);
                    p.push_str(&digits);
                    digits = p;
                }
                let body = if fl & TRIPLET_COMMA != 0 {
                    insert_commas(&digits, tens as usize, config.comma)
                } else {
                    digits
                };
                let blen = text_len(&body) as u32;
                let cs = blen + (tens << 24);
                emit_padded_full(sink, fl, fw, blen as i32, 0, &lead, &body, "", cs, config.comma);
            }
            'd' | 'i' | 'u' => {
                let a = cur.next();
                let intmax = fl & INTMAX != 0;
                let mut n64: u64;
                if conv == 'u' {
                    n64 = get_unsigned(a, intmax);
                } else {
                    let sv = get_signed(a, intmax);
                    n64 = sv as u64;
                    if sv < 0 {
                        n64 = (sv).wrapping_neg() as u64;
                        fl |= NEGATIVE;
                    }
                }
                n64 = apply_half_width(fl, n64);

                if fl & METRIC_SUFFIX != 0 {
                    let mut prm = pr;
                    if n64 < 1024 {
                        prm = 0;
                    } else if prm == -1 {
                        prm = 1;
                    }
                    let fv = (n64 as i64) as f64;
                    emit_float_f(sink, &mut fl, fw, prm, fv, config);
                    continue;
                }

                let digits = u64_to_decimal(n64);
                let body = if fl & TRIPLET_COMMA != 0 {
                    insert_commas(&digits, 3, config.comma)
                } else {
                    digits
                };
                let lead = lead_sign(fl);
                let blen = text_len(&body);
                let cs = (blen as u32) + (3 << 24);
                let pr_eff = if pr < 0 { 0 } else { pr };
                emit_padded_full(sink, fl, fw, pr_eff, 0, &lead, &body, "", cs, config.comma);
            }
            _ => {
                // unknown: как в оригинале — просто скопировать код конверсии,
                // ширина/флаги сброшены
                let body = conv.to_string();
                emit_padded_full(sink, 0, 0, 0, 0, "", &body, "", 0, config.comma);
            }
        }
        let _ = tz;
    }
    sink.written() - start_count
}

/// Путь `%f` / `doafloat`: metric-деление, затем `real_to_str` + `build_float`.
fn emit_float_f<S: CharSink>(
    sink: &mut S,
    fl: &mut u32,
    fw: i32,
    mut pr: i32,
    mut fv: f64,
    config: &FormatConfig,
) {
    if *fl & METRIC_SUFFIX != 0 {
        let divisor: f64 = if *fl & METRIC_1024 != 0 { 1024.0 } else { 1000.0 };
        while *fl < 0x0400_0000 {
            if fv < divisor && fv > -divisor {
                break;
            }
            fv /= divisor;
            *fl += 0x0100_0000;
        }
    }
    if pr == -1 {
        pr = 6;
    }
    let r = real_to_str(fv, pr as u32);
    if r.negative {
        *fl |= NEGATIVE;
    }
    let b = build_float(*fl, pr, &r.digits, r.decimal_pos, config.period, config.comma);
    emit_padded_full(sink, *fl, fw, 0, b.tz, &b.lead, &b.body, &b.tail, b.cs, config.comma);
}

// =====================================================================
// Публичные обёртки (sprintf / snprintf / callback)
// =====================================================================

/// Ядро в любой sink с текущими глобальными разделителями.
pub fn format_into<S: CharSink>(sink: &mut S, fmt: &str, args: &[FmtArg]) -> usize {
    let cfg = FormatConfig::current();
    format_into_with_config(sink, fmt, args, &cfg)
}

/// Аналог `stbsp_sprintf`: вся строка в `String`.
pub fn sprintf(fmt: &str, args: &[FmtArg]) -> String {
    let cfg = FormatConfig::current();
    format_with_config(fmt, args, &cfg)
}

/// Аналог `stbsp_vsprintf` (va_list заменён срезом).
pub fn vsprintf(fmt: &str, args: &[FmtArg]) -> String {
    sprintf(fmt, args)
}

/// Форматирование с явной конфигурацией в `String`.
pub fn format_with_config(fmt: &str, args: &[FmtArg], config: &FormatConfig) -> String {
    let mut out = String::new();
    format_into_with_config(&mut out, fmt, args, config);
    out
}

/// Аналог `stbsp_snprintf`: строка ≤ `count-1` символов (count с NUL),
/// возврат — would-be длина. При `count==0` строка пустая, возвращается
/// would-be длина (в оригинале такой вызов возвращает 0 и ничего не пишет).
pub fn snprintf(fmt: &str, args: &[FmtArg], count: usize) -> (String, usize) {
    if count == 0 {
        let mut sink = CountingSink { count: 0 };
        let would = format_into(&mut sink, fmt, args);
        return (String::new(), would);
    }
    let cfg = FormatConfig::current();
    let mut out = String::new();
    let would = {
        let mut sink = TruncatingSink {
            out: &mut out,
            capacity: count - 1,
            would_be: 0,
            written_chars: 0,
        };
        format_into_with_config(&mut sink, fmt, args, &cfg)
    };
    (out, would)
}

/// Аналог `stbsp_vsnprintf` (va_list заменён срезом).
pub fn vsnprintf(fmt: &str, args: &[FmtArg], count: usize) -> (String, usize) {
    snprintf(fmt, args, count)
}

/// Буквальная семантика `stbsp_vsnprintf` из данного исходника:
/// возвращает фактически записанную длину (≤ count-1), не would-be.
pub fn stbsp_snprintf_compat(fmt: &str, args: &[FmtArg], count: usize) -> (String, usize) {
    let (s, would) = snprintf(fmt, args, count);
    let ret = if count == 0 {
        0
    } else {
        would.min(count - 1)
    };
    (s, ret)
}

/// Аналог `stbsp_vsprintfcb`: callback на каждый символ, `false` — стоп.
pub fn format_cb<F: FnMut(char) -> bool>(fmt: &str, args: &[FmtArg], cb: F) -> usize {
    let cfg = FormatConfig::current();
    let mut sink = CallbackSink {
        cb,
        count: 0,
        stopped: false,
    };
    format_into_with_config(&mut sink, fmt, args, &cfg)
}

/// Аналог `stbsp_vsprintfcb` (имя из оригинала).
pub fn vsprintfcb<F: FnMut(char) -> bool>(fmt: &str, args: &[FmtArg], cb: F) -> usize {
    format_cb(fmt, args, cb)
}

// =====================================================================
// Тесты
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn fa_int(v: i32) -> FmtArg<'static> {
        FmtArg::Int32(v)
    }

    #[test]
    fn literal_and_percent() {
        assert_eq!(sprintf("hello", &[]), "hello");
        assert_eq!(sprintf("100%%", &[]), "100%");
        assert_eq!(sprintf("a%qb", &[]), "aqb"); // unknown: буква как есть
        assert_eq!(sprintf("end%", &[]), "end%"); // хвост % — буквально
    }

    #[test]
    fn integers() {
        assert_eq!(sprintf("%d", &[fa_int(42)]), "42");
        assert_eq!(sprintf("%d", &[fa_int(-42)]), "-42");
        assert_eq!(sprintf("%i", &[fa_int(7)]), "7");
        assert_eq!(sprintf("%u", &[FmtArg::UInt32(4000000000u32)]), "4000000000");
        assert_eq!(sprintf("%5d|", &[fa_int(42)]), "   42|");
        assert_eq!(sprintf("%-5d|", &[fa_int(42)]), "42   |");
        assert_eq!(sprintf("%05d", &[fa_int(42)]), "00042");
        assert_eq!(sprintf("%+d %+d", &[fa_int(5), fa_int(-5)]), "+5 -5");
        assert_eq!(sprintf("% d", &[fa_int(5)]), " 5");
        assert_eq!(sprintf("%.4d", &[fa_int(42)]), "0042");
        assert_eq!(sprintf("%8.4d|", &[fa_int(42)]), "    0042|");
        assert_eq!(sprintf("%.*d", &[fa_int(4), fa_int(42)]), "0042");
        assert_eq!(sprintf("%*d|", &[fa_int(5), fa_int(42)]), "   42|");
        assert_eq!(sprintf("%lld", &[FmtArg::Int64(-1234567890123)]), "-1234567890123");
        // без ll Int64 усекается до i32 (наша документированная коэрция)
        assert_eq!(sprintf("%d", &[FmtArg::Int64(-1234567890123)]), "-1912276171");
        assert_eq!(
            sprintf("%lld", &[FmtArg::Int64(1234567890123456789i64)]),
            "1234567890123456789"
        );
        assert_eq!(sprintf("%I64d", &[FmtArg::Int64(-9)]), "-9");
        assert_eq!(sprintf("%hhd", &[fa_int(-1)]), "-1");
        assert_eq!(sprintf("%hd", &[fa_int(70000)]), "4464"); // 70000 & 0xFFFF
        assert_eq!(sprintf("%d", &[fa_int(0)]), "0");
        // stb-квirk (сверено с оригиналом): %.0d для 0 печатает "0", в отличие от C99
        assert_eq!(sprintf("%.0d", &[fa_int(0)]), "0");
    }

    #[test]
    fn radix() {
        assert_eq!(sprintf("%x", &[FmtArg::UInt32(0xdead)]), "dead");
        assert_eq!(sprintf("%X", &[FmtArg::UInt32(0xdead)]), "DEAD");
        assert_eq!(sprintf("%#x", &[FmtArg::UInt32(0xdead)]), "0xdead");
        assert_eq!(sprintf("%#X", &[FmtArg::UInt32(0xdead)]), "0XDEAD");
        assert_eq!(sprintf("%o", &[FmtArg::UInt32(0o17)]), "17");
        assert_eq!(sprintf("%b", &[FmtArg::UInt32(5)]), "101");
        assert_eq!(sprintf("%#b", &[FmtArg::UInt32(5)]), "0b101");
        assert_eq!(sprintf("%B", &[FmtArg::UInt32(5)]), "101");
        assert_eq!(sprintf("%.0x", &[FmtArg::UInt32(0)]), "");
        assert_eq!(sprintf("%.4x", &[FmtArg::UInt32(0xab)]), "00ab");
        assert_eq!(sprintf("%08x", &[FmtArg::UInt32(0xab)]), "000000ab");
        assert_eq!(sprintf("%llx", &[FmtArg::UInt64(0x1_0000_0001)]), "100000001");
        // %p в оригинале падает в %X — верхний регистр
        assert_eq!(sprintf("%p", &[FmtArg::Ptr(0xabc)]), "0000000000000ABC");
    }

    #[test]
    fn strings_chars() {
        assert_eq!(sprintf("%s", &[FmtArg::Str(Some("hi"))]), "hi");
        assert_eq!(sprintf("%s", &[FmtArg::Str(None)]), "null");
        assert_eq!(sprintf("%5s|", &[FmtArg::Str(Some("hi"))]), "   hi|");
        assert_eq!(sprintf("%-5s|", &[FmtArg::Str(Some("hi"))]), "hi   |");
        assert_eq!(sprintf("%.2s", &[FmtArg::Str(Some("hello"))]), "he");
        assert_eq!(sprintf("%c%c", &[FmtArg::Char('a'), fa_int('b' as i32)]), "ab");
        assert_eq!(sprintf("%3c|", &[FmtArg::Char('x')]), "  x|");
    }

    #[test]
    fn floats_basic() {
        assert_eq!(sprintf("%f", &[FmtArg::Float(1.5)]), "1.500000");
        assert_eq!(sprintf("%f", &[FmtArg::Float(-1.5)]), "-1.500000");
        assert_eq!(sprintf("%f", &[FmtArg::Float(0.0)]), "0.000000");
        assert_eq!(sprintf("%.2f", &[FmtArg::Float(3.14159)]), "3.14");
        assert_eq!(sprintf("%.0f", &[FmtArg::Float(2.5)]), "3");
        assert_eq!(sprintf("%.0f", &[FmtArg::Float(3.5)]), "4");
        assert_eq!(sprintf("%e", &[FmtArg::Float(12345.678)]), "1.234568e+04");
        assert_eq!(sprintf("%E", &[FmtArg::Float(12345.678)]), "1.234568E+04");
        assert_eq!(sprintf("%.2e", &[FmtArg::Float(0.00123)]), "1.23e-03");
        assert_eq!(sprintf("%g", &[FmtArg::Float(1.5)]), "1.5");
        assert_eq!(sprintf("%g", &[FmtArg::Float(100000.0)]), "100000");
        assert_eq!(sprintf("%g", &[FmtArg::Float(1000000.0)]), "1e+06");
        assert_eq!(sprintf("%g", &[FmtArg::Float(0.0001)]), "0.0001");
        assert_eq!(sprintf("%g", &[FmtArg::Float(0.00001)]), "1e-05");
        assert_eq!(sprintf("%10.3f|", &[FmtArg::Float(1.5)]), "     1.500|");
        assert_eq!(sprintf("%+f", &[FmtArg::Float(1.5)]), "+1.500000");
        assert_eq!(sprintf("%f", &[FmtArg::Float(f64::INFINITY)]), "Inf");
        assert_eq!(sprintf("%f", &[FmtArg::Float(f64::NAN)]), "NaN");
        assert_eq!(sprintf("%e", &[FmtArg::Float(f64::NEG_INFINITY)]), "-Inf");
        assert_eq!(sprintf("%g", &[FmtArg::Float(0.0)]), "0");
    }

    #[test]
    fn floats_more() {
        // сверено с оригинальным C: stb теряет последнюю цифру (...550, не ...555)
        assert_eq!(sprintf("%.20f", &[FmtArg::Float(0.1)]), "0.10000000000000000550");
        assert_eq!(sprintf("%f", &[FmtArg::Float(1e20)]), "100000000000000000000.000000");
        assert_eq!(sprintf("%e", &[FmtArg::Float(1e-300)]), "1.000000e-300");
        assert_eq!(sprintf("%.15e", &[FmtArg::Float(2.5)]), "2.500000000000000e+00");
        assert_eq!(sprintf("%g", &[FmtArg::Float(1234567.0)]), "1.23457e+06");
        assert_eq!(sprintf("%.3g", &[FmtArg::Float(1234.5)]), "1.23e+03");
        assert_eq!(sprintf("%a", &[FmtArg::Float(1.5)]), "0x1.800000p+0");
        // сверено с оригиналом: префикс "0x" маленький даже у %A
        assert_eq!(sprintf("%A", &[FmtArg::Float(1.5)]), "0x1.800000P+0");
        assert_eq!(sprintf("%.2a", &[FmtArg::Float(1.5)]), "0x1.80p+0");
        assert_eq!(sprintf("%a", &[FmtArg::Float(0.0)]), "0x0.000000p+0");
        assert_eq!(sprintf("%a", &[FmtArg::Float(-2.0)]), "-0x1.000000p+1");
        assert_eq!(sprintf("%.3f", &[FmtArg::Float(0.0004)]), "0.000");
        assert_eq!(sprintf("%f", &[FmtArg::Float(5e-324)]), "0.000000");
    }

    #[test]
    fn triplet_and_metric() {
        assert_eq!(sprintf("%'d", &[fa_int(1234567)]), "1,234,567");
        assert_eq!(sprintf("%'d", &[fa_int(-1234)]), "-1,234");
        assert_eq!(sprintf("%'.2f", &[FmtArg::Float(12345.678)]), "12,345.68");
        // сверено с оригиналом (примеры в шапке stb_sprintf.h расходятся с кодом):
        // 1000 < 1024 => pr=0; без precision у int+metric pr=1
        assert_eq!(sprintf("%$d", &[fa_int(1000)]), "1 k");
        assert_eq!(sprintf("%$.2d", &[fa_int(2536000)]), "2.54 M");
        assert_eq!(sprintf("%$$d", &[fa_int(2536000)]), "2.4 Mi");
        assert_eq!(sprintf("%$$$d", &[fa_int(2536000)]), "2.4 M");
        assert_eq!(sprintf("%_$d", &[fa_int(2536000)]), "2.5M");
    }

    #[test]
    fn truncation_and_compat() {
        let a = [fa_int(123456)];
        let (s, would) = snprintf("%d", &a, 4);
        assert_eq!(s, "123");
        assert_eq!(would, 6);
        let (s2, ret2) = stbsp_snprintf_compat("%d", &a, 4);
        assert_eq!(s2, "123");
        assert_eq!(ret2, 3);
        let (s3, w3) = snprintf("%d", &a, 0);
        assert_eq!(s3, "");
        assert_eq!(w3, 6);
        let (s4, w4) = snprintf("hi %s", &[FmtArg::Str(Some("there"))], 64);
        assert_eq!(s4, "hi there");
        assert_eq!(w4, 8);
    }

    #[test]
    fn percent_n() {
        let cell = Cell::new(-1i32);
        let out = sprintf("ab%nc", &[FmtArg::N(&cell)]);
        assert_eq!(out, "abc");
        assert_eq!(cell.get(), 2);
        let cell2 = Cell::new(0i32);
        let _ = sprintf("%d%n", &[fa_int(42), FmtArg::N(&cell2)]);
        assert_eq!(cell2.get(), 2);
    }

    #[test]
    fn callback_sink() {
        let mut collected = String::new();
        let n = format_cb("x=%d", &[fa_int(9)], |c| {
            collected.push(c);
            true
        });
        assert_eq!(collected, "x=9");
        assert_eq!(n, 3);
        let mut cnt = 0usize;
        let n2 = format_cb("abcdef", &[], |_c| {
            cnt += 1;
            cnt < 3
        });
        assert_eq!(n2, 3); // стоп на третьем символе (count уже увеличен)
    }

    #[test]
    fn float_internals() {
        let (bits, expo, neg) = real_to_parts(1.5);
        assert_eq!(bits, (1u64 << 51));
        assert_eq!(expo, 0);
        assert_eq!(neg, 0);
        let (b2, e2, n2) = real_to_parts(-2.0);
        assert_eq!(b2, 0);
        assert_eq!(e2, 1);
        assert_eq!(n2, 1);

        let r = real_to_str(0.0, 6);
        assert_eq!(r.digits, "0");
        assert_eq!(r.decimal_pos, 1);
        let r = real_to_str(f64::INFINITY, 6);
        assert_eq!(r.digits, "Inf");
        assert_eq!(r.decimal_pos, SPECIAL);
        let r = real_to_str(f64::NAN, 6);
        assert_eq!(r.digits, "NaN");

        let (h, l) = raise_to_power10(1.0, 5);
        assert!((h - 100000.0).abs() < 1e-6, "h={h}");
        assert!(l.abs() < 1e-6, "l={l}");
        let (h2, _) = raise_to_power10(3.0, -2);
        assert!((h2 - 0.03).abs() < 1e-15, "h2={h2}");
        let (h3, _) = raise_to_power10(1.0, 100);
        assert!(((h3 / 1e100) - 1.0).abs() < 1e-12, "h3={h3:e}");
        let (h4, _) = raise_to_power10(1.0, -100);
        assert!(((h4 / 1e-100) - 1.0).abs() < 1e-12, "h4={h4:e}");
    }

    #[test]
    fn separators_config() {
        let cfg = FormatConfig {
            comma: ' ',
            period: ',',
        };
        assert_eq!(
            format_with_config("%'d %.1f", &[fa_int(1234567), FmtArg::Float(1.5)], &cfg),
            "1 234 567 1,5"
        );
    }

    #[test]
    fn missing_and_wrong_args() {
        assert_eq!(sprintf("%d", &[]), "0");
        assert_eq!(sprintf("%s", &[]), "null");
        assert_eq!(sprintf("%f", &[]), "0.000000");
        assert_eq!(sprintf("%d", &[FmtArg::Float(3.9)]), "3"); // коэрция
    }
}
