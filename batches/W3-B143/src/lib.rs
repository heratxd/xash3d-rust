//! Порт `xash3d/mainui/unicode_strtools.cpp` (673 строки) +
//! `xash3d/mainui/unicode_strtools.h` (88 строк) — инструменты работы
//! с Unicode-строками главного меню: декодеры/энкодеры UTF-8/16/32,
//! валидация, ремонт (repair), зачистка непечатных символов и mean-space,
//! wide-токенизатор.
//!
//! Соответствие C++ -> Rust:
//! - Сырые указатели заменены срезами `&[u8]` / `&[u16]` / `&[u32]` /
//!   `&mut [..]`; входные срезы трактуются как C-строки: обработка
//!   останавливается на первом нулевом элементе либо на конце среза —
//!   отсутствие терминатора эквивалентно чтению завершающего `\0`.
//! - Возвращаемые C-указатели (`Q_UnicodeAdvance`, `Q_AdvanceSpace`,
//!   `Q_ReadUToken`, `StripUnprintableWorker`, `StripWhitespaceWorker`)
//!   заменены смещениями (`usize`) от начала входного среза.
//! - Конвертеры сохраняют C-контракт: параметр `cubDestSizeInBytes`
//!   (ёмкость приёмника в байтах), запись завершающего нуля,
//!   возврат `(nOut + 1) * sizeof(T_OUT)` (байты, включая терминатор),
//!   остановка перед элементом, не влезающим в `nMaxOut =
//!   cubDestSizeInBytes / sizeof(T_OUT) - 1`, и битовая политика
//!   `EStringConvertErrorPolicy` (бит 1 = SKIP, бит 2 = FAIL,
//!   бит 4 в шаблоне игнорируется — ASSERT-ветка в C++ пуста).
//! - Шаблон `Q_UnicodeConvertT` (cpp:101-170) -> приватный обобщённый
//!   [`unicode_convert_t`] на fn-параметрах декодер/энкодер; его
//!   null-ветка (cpp:144-168, «размер без записи») в C++ багнута
//!   (`nOut` там никогда не увеличивается) и как срезовый API не
//!   портируется — вместо неё есть `*_len`-функции и Vec-хелперы
//!   (см. NEEDS в SUMMARY.md).
//! - Воспроизведены квирки оригинала (подробно — в SUMMARY.md):
//!   signed-promotion в условии `Q_UTF16ToUChar32` (одиночный
//!   high-surrogate + младший второй элемент комбинируется в
//!   валидный кодпоинт, в отличие от unsigned-версии для UTF-32),
//!   stale-байты после компакции в `Q_StripUnprintableAndSpace`,
//!   возврат только `bStrippedAny` из него же, возврат флага ошибки
//!   из `V_UTF8ToUChar32`.
//! - `iswspace` из `<wctype.h>` — внешняя платформозависимая
//!   зависимость: вынесена в трейт [`WideCharClassifier`] (помечен
//!   dedup); по умолчанию [`DefaultWideCharClassifier`] на
//!   `char::is_whitespace`.
//!
//! Зависимые типы повторены локально и помечены `integrator: dedup`:
//! `qboolean`/`byte` из `extdll_menu.h`, `uchar16`/`uchar32` из
//! заголовка этого же файла. `wchar_t` — `u32` (Linux-сборка:
//! там `wchar_t` 32-битный; ветка `_WIN32` заголовка с 16-битным
//! `wchar_t` здесь не представлена).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

/// integrator: dedup with `mainui/extdll_menu.h:78` —
/// C: `typedef int qboolean;`.
pub type qboolean = i32;

/// integrator: dedup with `mainui/extdll_menu.h:79` —
/// C: `typedef unsigned char byte;`.
pub type byte = u8;

/// C (`unicode_strtools.h:40`, не-Windows ветка):
/// `typedef unsigned short uchar16;` — единица UTF-16.
pub type uchar16 = u16;

/// Алиас [`uchar16`] в CamelCase.
pub type UChar16 = uchar16;

/// C (`unicode_strtools.h:41`): `typedef unsigned int uchar32;` —
/// кодпоинт (значение UTF-32), также единица UTF-32.
pub type uchar32 = u32;

/// Алиас [`uchar32`] в CamelCase.
pub type UChar32 = uchar32;

/// Linux `wchar_t` (32 бита) как кодпоинт; интегратору: при слиянии
/// с общим слоем заменить каноническим `wchar_t` мейн-крейта (i32,
/// битово тот же набор значений).
pub type WChar = u32;

// =====================================================================
// Политика ошибок конвертации (unicode_strtools.h:45-58)
// =====================================================================

/// C: `enum EStringConvertErrorPolicy` (`unicode_strtools.h:45-58`).
/// В C значения используются побитово (`ePolicy & STRINGCONVERT_SKIP`),
/// поэтому здесь дополнительно есть [`Self::bits`] и [`Self::from_bits`].
/// Флаги `_STRINGCONVERTFLAG_*` — associated consts (в C это те же
/// числовые значения 1/2/4, что у FAIL/SKIP/ASSERT_REPLACE).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EStringConvertErrorPolicy {
    #[default]
    STRINGCONVERT_REPLACE = 0,
    STRINGCONVERT_SKIP = 1,
    STRINGCONVERT_FAIL = 2,
    STRINGCONVERT_ASSERT_REPLACE = 4,
    STRINGCONVERT_ASSERT_SKIP = 5,
    STRINGCONVERT_ASSERT_FAIL = 6,
}

impl EStringConvertErrorPolicy {
    /// C: `_STRINGCONVERTFLAG_SKIP = 1` (`unicode_strtools.h:47`).
    pub const _STRINGCONVERTFLAG_SKIP: Self = Self::STRINGCONVERT_SKIP;
    /// C: `_STRINGCONVERTFLAG_FAIL = 2` (`unicode_strtools.h:48`).
    pub const _STRINGCONVERTFLAG_FAIL: Self = Self::STRINGCONVERT_FAIL;
    /// C: `_STRINGCONVERTFLAG_ASSERT = 4` (`unicode_strtools.h:49`) —
    /// численно равен `STRINGCONVERT_ASSERT_REPLACE`.
    pub const _STRINGCONVERTFLAG_ASSERT: Self = Self::STRINGCONVERT_ASSERT_REPLACE;

    /// Числовое значение политики (для битовых проверок как в C).
    pub const fn bits(self) -> i32 {
        self as i32
    }

    /// Политика по числовому значению. Известные C++ значения:
    /// 0, 1, 2, 4, 5, 6; прочие комбинации битов (например 3 или 7,
    /// которые C++ приняла бы и трактовала побитово) -> `None`.
    pub const fn from_bits(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::STRINGCONVERT_REPLACE),
            1 => Some(Self::STRINGCONVERT_SKIP),
            2 => Some(Self::STRINGCONVERT_FAIL),
            4 => Some(Self::STRINGCONVERT_ASSERT_REPLACE),
            5 => Some(Self::STRINGCONVERT_ASSERT_SKIP),
            6 => Some(Self::STRINGCONVERT_ASSERT_FAIL),
            _ => None,
        }
    }
}

// =====================================================================
// iswspace: минимальный трейт (dedup — libc iswspace)
// =====================================================================

/// integrator: dedup — обёртка над платформенным `iswspace`
/// (`<wctype.h>`, cpp:33/433/493/593/603). Интегратор обязан подать
/// классификатор, повторяющий libc-семантику текущей локали процесса
/// (настоящий `iswspace(wchar_t)`); см. NEEDS в SUMMARY.md.
pub trait WideCharClassifier {
    /// Эквивалент C `iswspace((wint_t)w) != 0`.
    fn is_wide_space(&self, w: u32) -> bool;
}

/// Классификатор по умолчанию: Unicode White_Space
/// (`char::is_whitespace`). Замена, а не точная копия локалевого
/// `iswspace` — расхождения возможны для экзотических кодпоинтов.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultWideCharClassifier;

impl WideCharClassifier for DefaultWideCharClassifier {
    fn is_wide_space(&self, w: u32) -> bool {
        char::from_u32(w).map_or(false, |c| c.is_whitespace())
    }
}

// =====================================================================
// Проверка валидности кодпоинта и single-char конверсии
// =====================================================================

/// C++: `Q_IsValidUChar32` (`unicode_strtools.cpp:40-45`).
/// `> 0x10FFFF`, суррогаты UTF-16, оканчивающиеся на FFFE/FFFF и
/// диапазон `0x00FDD0..=0x00FDEF` — невалидны. Арифметика — как в C
/// у `unsigned int`: вычитания с закручиванием (wrapping).
pub fn Q_IsValidUChar32(uVal: uchar32) -> bool {
    uVal < 0x110000
        && uVal.wrapping_sub(0x00D800) > 0x7FF
        && (uVal & 0xFFFF) < 0xFFFE
        && uVal.wrapping_sub(0x00FDD0) > 0x1F
}

/// C++: `Q_UTF32ToUChar32` (`unicode_strtools.cpp:48-76`).
/// Читает до двух элементов UTF-32 (как UTF-16: суррогатная пара
/// внутри u32-элементов). Возврат — сколько элементов входа съедено.
/// Арифметика unsigned/wrapping, как в оригинале; отсутствующий
/// второй элемент трактуется как 0.
/// Внимание: ветка с `wrapping_sub` для второго элемента = 0 даёт
/// ошибку — в отличие от [`Q_UTF16ToUChar32`] (см. там).
pub fn Q_UTF32ToUChar32(pUTF32: &[uchar32], uVal: &mut uchar32, bErr: &mut bool) -> i32 {
    let first = pUTF32.first().copied().unwrap_or(0);
    let second = pUTF32.get(1).copied().unwrap_or(0);
    if Q_IsValidUChar32(first) {
        *uVal = first;
        *bErr = false;
        return 1;
    } else if first.wrapping_sub(55296) >= 0x400 || second.wrapping_sub(56320) >= 0x400 {
        *uVal = 63;
        *bErr = true;
        return 1;
    } else {
        let mut v = second.wrapping_add(first.wrapping_sub(55287) << 10);
        if Q_IsValidUChar32(v) {
            *bErr = false;
        } else {
            v = 63;
            *bErr = true;
        }
        *uVal = v;
        return 2;
    }
}

/// C++: `Q_UChar32ToUTF32Len` (`unicode_strtools.cpp:79-82`).
pub fn Q_UChar32ToUTF32Len(uVal: uchar32) -> i32 {
    if uVal > 0xFFFF {
        2
    } else {
        1
    }
}

/// C++: `Q_UChar32ToUTF32` (`unicode_strtools.cpp:85-98`).
/// Для `uVal > 0xFFFF` пишет суррогатную пару в два u32-элемента.
/// Возвращает число записанных элементов; если приёмник короче
/// нужного — пишет только влезающее (в C это было бы UB).
pub fn Q_UChar32ToUTF32(uVal: uchar32, pUTF32: &mut [uchar32]) -> i32 {
    if uVal <= 0xFFFF {
        if !pUTF32.is_empty() {
            pUTF32[0] = uVal;
        }
        1
    } else {
        if pUTF32.len() > 1 {
            pUTF32[1] = (uVal & 0x3FF) | 0xDC00;
            pUTF32[0] = ((uVal - 0x10000) >> 10) | 0xD800;
        } else if pUTF32.len() == 1 {
            pUTF32[0] = ((uVal - 0x10000) >> 10) | 0xD800;
        }
        2
    }
}

/// C++: `Q_UChar32ToUTF8Len` (`unicode_strtools.cpp:173-182`).
pub fn Q_UChar32ToUTF8Len(uVal: uchar32) -> i32 {
    if uVal <= 0x7F {
        return 1;
    }
    if uVal > 0x7FF {
        return (uVal > 0xFFFF) as i32 + 3;
    }
    2
}

/// C++: `Q_UChar32ToUTF16Len` (`unicode_strtools.cpp:185-188`).
pub fn Q_UChar32ToUTF16Len(uVal: uchar32) -> i32 {
    if uVal > 0xFFFF {
        2
    } else {
        1
    }
}

/// C++: `Q_UChar32ToUTF16` (`unicode_strtools.cpp:191-204`).
/// Возвращает число записанных u16-элементов; короткий приёмник —
/// записывается только влезающее (в C — UB).
pub fn Q_UChar32ToUTF16(uVal: uchar32, pUTF16Out: &mut [uchar16]) -> i32 {
    if uVal <= 0xFFFF {
        if !pUTF16Out.is_empty() {
            pUTF16Out[0] = uVal as uchar16;
        }
        1
    } else {
        if pUTF16Out.len() > 1 {
            pUTF16Out[1] = ((uVal & 0x3FF) | 0xDC00) as uchar16;
            pUTF16Out[0] = (((uVal - 0x10000) >> 10) | 0xD800) as uchar16;
        } else if pUTF16Out.len() == 1 {
            pUTF16Out[0] = (((uVal - 0x10000) >> 10) | 0xD800) as uchar16;
        }
        2
    }
}

/// C++: `Q_UChar32ToUTF8` (`unicode_strtools.cpp:207-235`).
/// Пишет байты UTF-8 (в C — в `char*`, здесь — в `&mut [u8]`).
/// Возвращает число записанных байт; короткий приёмник —
/// записывается только влезающее (в C — UB).
pub fn Q_UChar32ToUTF8(uVal: uchar32, pUTF8Out: &mut [u8]) -> i32 {
    let mut put = |i: usize, v: u32| {
        if i < pUTF8Out.len() {
            pUTF8Out[i] = v as u8;
        }
    };
    if uVal <= 0x7F {
        put(0, uVal);
        1
    } else if uVal <= 0x7FF {
        put(0, (uVal >> 6) | 0xC0);
        put(1, (uVal & 0x3F) | 0x80);
        2
    } else if uVal <= 0xFFFF {
        put(0, (uVal >> 12) | 0xE0);
        put(2, (uVal & 0x3F) | 0x80);
        put(1, ((uVal >> 6) & 0x3F) | 0x80);
        3
    } else {
        put(0, ((uVal >> 18) & 7) | 0xF0);
        put(1, ((uVal >> 12) & 0x3F) | 0x80);
        put(3, (uVal & 0x3F) | 0x80);
        put(2, ((uVal >> 6) & 0x3F) | 0x80);
        4
    }
}

/// C++: `Q_UTF16ToUChar32` (`unicode_strtools.cpp:238-266`).
/// Возврат — число съеденных u16-элементов (1 или 2).
///
/// Квирк оригинала воспроизведён точно: `uchar16` в выражении
/// `pUTF16[0] - 55296` повышается до знакового `int`, поэтому
/// условие ошибки срабатывает только для *больших* значений.
/// Следствие: одиночный high-surrogate (`0xD800..=0xDBFF`),
/// за которым следует элемент `< 0xDC00` (включая терминатор 0
/// при отсутствии второго элемента — здесь трактуется как 0),
/// комбинируется в валидный кодпоинт и «съедает» второй элемент
/// без ошибки. В [`Q_UTF32ToUChar32`] такой же вход даёт `'?'`
/// из-за unsigned-арифметики.
pub fn Q_UTF16ToUChar32(pUTF16: &[uchar16], uValueOut: &mut uchar32, bErrorOut: &mut bool) -> i32 {
    let first = pUTF16.first().copied().unwrap_or(0) as i32;
    let second = pUTF16.get(1).copied().unwrap_or(0) as i32;
    if Q_IsValidUChar32(first as uchar32) {
        *uValueOut = first as uchar32;
        *bErrorOut = false;
        return 1;
    } else if first - 55296 >= 0x400 || second - 56320 >= 0x400 {
        *uValueOut = 63;
        *bErrorOut = true;
        return 1;
    } else {
        let mut v = (second as uchar32).wrapping_add(((first - 55287) as uchar32) << 10);
        if Q_IsValidUChar32(v) {
            *bErrorOut = false;
        } else {
            v = 63;
            *bErrorOut = true;
        }
        *uValueOut = v;
        return 2;
    }
}

fn utf8_decode_finished(
    u_value: uchar32,
    u_min_value: uchar32,
    n_bytes: i32,
    u_value_out: &mut uchar32,
    b_error_out: &mut bool,
) -> i32 {
    if u_value >= u_min_value && Q_IsValidUChar32(u_value) {
        *u_value_out = u_value;
        *b_error_out = false;
    } else {
        *u_value_out = '?' as uchar32;
        *b_error_out = true;
    }
    n_bytes
}

fn utf8_decode_error(n_bytes: i32, u_value_out: &mut uchar32, b_error_out: &mut bool) -> i32 {
    *u_value_out = '?' as uchar32;
    *b_error_out = true;
    n_bytes
}

/// C++: `Q_UTF8ToUChar32` (`unicode_strtools.cpp:307-376`) —
/// декодирование одного символа из UTF-8. 6-байтные последовательности
/// CESU-8 (UTF-16 суррогатная пара, перекодированная в UTF-8) трактуются
/// как один корректный 4-байтный символ. Возврат — число съеденных байт
/// (при ошибке — сколько было распознано до неё, минимум 1); ошибка ->
/// значение `'?'` (63) и `b_error_out = true`.
///
/// Отсутствующие байты за концом среза читаются как 0 (эквивалент
/// чтения терминатора в C); пустой срез -> значение 0, без ошибки,
/// съедено 1 — как `\0` в оригинале.
#[allow(unused_assignments)] // u_min_value = 0 как в C, дальше перезаписывается по длине
pub fn Q_UTF8ToUChar32(pUTF8: &[u8], uValueOut: &mut uchar32, bErrorOut: &mut bool) -> i32 {
    let byte_at = |i: usize| pUTF8.get(i).copied().unwrap_or(0);

    let mut n_bytes: i32 = 1;
    let mut u_value = byte_at(0) as uchar32;
    let mut u_min_value: uchar32 = 0;

    // 0....... single byte
    if u_value < 0x80 {
        *uValueOut = u_value;
        *bErrorOut = false;
        return n_bytes;
    }

    // Ожидается как минимум двухбайтная последовательность:
    // 0xC0 <= first <= 0xF7, второй байт — continuation.
    if u_value.wrapping_sub(0xC0) > 0x37 || (byte_at(1) & 0xC0) != 0x80 {
        return utf8_decode_error(n_bytes, uValueOut, bErrorOut);
    }
    u_value = (u_value << 6)
        .wrapping_sub(0xC0 << 6)
        .wrapping_add(byte_at(1) as uchar32)
        .wrapping_sub(0x80);
    n_bytes = 2;
    u_min_value = 0x80;

    // 110..... two-byte lead byte
    if u_value & (0x20 << 6) == 0 {
        return utf8_decode_finished(u_value, u_min_value, n_bytes, uValueOut, bErrorOut);
    }

    // Ожидается как минимум трёхбайтная последовательность.
    if (byte_at(2) & 0xC0) != 0x80 {
        return utf8_decode_error(n_bytes, uValueOut, bErrorOut);
    }
    u_value = (u_value << 6)
        .wrapping_sub(0x20 << 12)
        .wrapping_add(byte_at(2) as uchar32)
        .wrapping_sub(0x80);
    n_bytes = 3;
    u_min_value = 0x800;

    // 1110.... three-byte lead byte
    if u_value & (0x10 << 12) == 0 {
        // decodeFinishedMaybeCESU8: полная суррогатная пара UTF-16,
        // перекодированная в UTF-8 (0xD800..0xDBFF + 0xDC00..0xDFFF).
        if u_value.wrapping_sub(0xD800) < 0x400
            && byte_at(3) == 0xED
            && byte_at(4).wrapping_sub(0xB0) < 0x10
            && (byte_at(5) & 0xC0) == 0x80
        {
            u_value = 0x10000u32
                .wrapping_add(u_value.wrapping_sub(0xD800) << 10)
                .wrapping_add(((byte_at(4).wrapping_sub(0xB0)) as uchar32) << 6)
                .wrapping_add(byte_at(5) as uchar32)
                .wrapping_sub(0x80);
            n_bytes = 6;
            u_min_value = 0x10000;
        }
        return utf8_decode_finished(u_value, u_min_value, n_bytes, uValueOut, bErrorOut);
    }

    // Ожидается четырёхбайтная последовательность.
    if (byte_at(3) & 0xC0) != 0x80 {
        return utf8_decode_error(n_bytes, uValueOut, bErrorOut);
    }
    u_value = (u_value << 6)
        .wrapping_sub(0x10 << 18)
        .wrapping_add(byte_at(3) as uchar32)
        .wrapping_sub(0x80);
    n_bytes = 4;
    u_min_value = 0x10000;

    // 11110... four-byte lead byte -> finished
    utf8_decode_finished(u_value, u_min_value, n_bytes, uValueOut, bErrorOut)
}

/// C++: `V_UTF8ToUChar32` (`unicode_strtools.cpp:662-667`).
/// Квирк: возвращает флаг *ошибки* как `qboolean` (1 = ошибка,
/// 0 = успех), а не «успех» — дословно как в оригинале.
pub fn V_UTF8ToUChar32(pUTF8: &[u8], uValueOut: &mut uchar32) -> qboolean {
    let mut b_error = false;
    Q_UTF8ToUChar32(pUTF8, uValueOut, &mut b_error);
    b_error as qboolean
}

// =====================================================================
// Обобщённая конвертация (шаблон Q_UnicodeConvertT, cpp:101-170)
// =====================================================================

trait ConvElem: Copy + PartialEq {
    const SIZE: i32;
    const ZERO: Self;
}

macro_rules! impl_conv_elem {
    ($t:ty, $size:expr) => {
        impl ConvElem for $t {
            const SIZE: i32 = $size;
            const ZERO: Self = 0;
        }
    };
}
impl_conv_elem!(u8, 1);
impl_conv_elem!(u16, 2);
impl_conv_elem!(u32, 4);

/// Порт не-null ветки шаблона `Q_UnicodeConvertT` (cpp:109-170):
/// цикл `while (*pIn)`, проверка влезания второго элемента,
/// политика SKIP (вычесть только что записанное) / FAIL
/// (`pOut[0] = 0; return 0;`) / иначе REPLACE (оставить `'?'`),
/// терминатор в конце, возврат `(nOut + 1) * sizeof(T_OUT)`.
/// Ёмкость дополнительно ограничена длиной среза `dest`
/// (в C выход за буфер был бы UB).
fn unicode_convert_t<In, Out>(
    p_in: &[In],
    p_out: &mut [Out],
    cub_dest_size_in_bytes: i32,
    e_policy: EStringConvertErrorPolicy,
    in_to_uchar32: impl Fn(&[In], &mut uchar32, &mut bool) -> i32,
    uchar32_to_out_len: impl Fn(uchar32) -> i32,
    uchar32_to_out: impl Fn(uchar32, &mut [Out]) -> i32,
) -> i32
where
    In: ConvElem,
    Out: ConvElem,
{
    if p_out.is_empty() {
        return 0;
    }
    let mut n_max_out = cub_dest_size_in_bytes / Out::SIZE - 1;
    if n_max_out <= 0 {
        return 0;
    }
    // Безопасность среза: не писать за пределы переданного буфера.
    let cap = p_out.len() as i32 - 1;
    if cap < n_max_out {
        n_max_out = cap;
    }
    if n_max_out <= 0 {
        return 0;
    }

    let policy = e_policy.bits();
    let mut n_out: i32 = 0;
    let mut pos: usize = 0;
    while pos < p_in.len() && p_in[pos] != In::ZERO {
        let mut b_err = false;
        let mut u_val: uchar32 = 0;
        let consumed = in_to_uchar32(&p_in[pos..], &mut u_val, &mut b_err);
        let n_out_elems = uchar32_to_out_len(u_val);
        if n_out_elems + n_out > n_max_out {
            break;
        }
        n_out += uchar32_to_out(u_val, &mut p_out[n_out as usize..]);
        if b_err {
            if policy & EStringConvertErrorPolicy::STRINGCONVERT_SKIP.bits() != 0 {
                n_out -= n_out_elems;
            } else if policy & EStringConvertErrorPolicy::STRINGCONVERT_FAIL.bits() != 0 {
                p_out[0] = Out::ZERO;
                return 0;
            }
            // Иначе (REPLACE и ASSERT_REPLACE) — оставить `'?'`.
        }
        pos += consumed.max(1) as usize;
    }

    p_out[n_out as usize] = Out::ZERO;
    (n_out + 1) * Out::SIZE
}

/// C++: `Q_UTF8ToUTF16` (`unicode_strtools.cpp:269-272`).
pub fn Q_UTF8ToUTF16(
    pUTF8: &[u8],
    pUTF16: &mut [uchar16],
    cubDestSizeInBytes: i32,
    ePolicy: EStringConvertErrorPolicy,
) -> i32 {
    unicode_convert_t(
        pUTF8,
        pUTF16,
        cubDestSizeInBytes,
        ePolicy,
        Q_UTF8ToUChar32,
        Q_UChar32ToUTF16Len,
        Q_UChar32ToUTF16,
    )
}

/// C++: `Q_UTF8ToUTF32` (`unicode_strtools.cpp:275-278`).
pub fn Q_UTF8ToUTF32(
    pUTF8: &[u8],
    pUTF32: &mut [uchar32],
    cubDestSizeInBytes: i32,
    ePolicy: EStringConvertErrorPolicy,
) -> i32 {
    unicode_convert_t(
        pUTF8,
        pUTF32,
        cubDestSizeInBytes,
        ePolicy,
        Q_UTF8ToUChar32,
        Q_UChar32ToUTF32Len,
        Q_UChar32ToUTF32,
    )
}

/// C++: `Q_UTF16ToUTF8` (`unicode_strtools.cpp:281-284`).
pub fn Q_UTF16ToUTF8(
    pUTF16: &[uchar16],
    pUTF8: &mut [u8],
    cubDestSizeInBytes: i32,
    ePolicy: EStringConvertErrorPolicy,
) -> i32 {
    unicode_convert_t(
        pUTF16,
        pUTF8,
        cubDestSizeInBytes,
        ePolicy,
        Q_UTF16ToUChar32,
        Q_UChar32ToUTF8Len,
        Q_UChar32ToUTF8,
    )
}

/// C++: `Q_UTF16ToUTF32` (`unicode_strtools.cpp:287-290`).
pub fn Q_UTF16ToUTF32(
    pUTF16: &[uchar16],
    pUTF32: &mut [uchar32],
    cubDestSizeInBytes: i32,
    ePolicy: EStringConvertErrorPolicy,
) -> i32 {
    unicode_convert_t(
        pUTF16,
        pUTF32,
        cubDestSizeInBytes,
        ePolicy,
        Q_UTF16ToUChar32,
        Q_UChar32ToUTF32Len,
        Q_UChar32ToUTF32,
    )
}

/// C++: `Q_UTF32ToUTF8` (`unicode_strtools.cpp:293-296`).
pub fn Q_UTF32ToUTF8(
    pUTF32: &[uchar32],
    pUTF8: &mut [u8],
    cubDestSizeInBytes: i32,
    ePolicy: EStringConvertErrorPolicy,
) -> i32 {
    unicode_convert_t(
        pUTF32,
        pUTF8,
        cubDestSizeInBytes,
        ePolicy,
        Q_UTF32ToUChar32,
        Q_UChar32ToUTF8Len,
        Q_UChar32ToUTF8,
    )
}

/// C++: `Q_UTF32ToUTF16` (`unicode_strtools.cpp:299-302`).
pub fn Q_UTF32ToUTF16(
    pUTF32: &[uchar32],
    pUTF16: &mut [uchar16],
    cubDestSizeInBytes: i32,
    ePolicy: EStringConvertErrorPolicy,
) -> i32 {
    unicode_convert_t(
        pUTF32,
        pUTF16,
        cubDestSizeInBytes,
        ePolicy,
        Q_UTF32ToUChar32,
        Q_UChar32ToUTF16Len,
        Q_UChar32ToUTF16,
    )
}

// =====================================================================
// Vec/String-хелперы поверх C-конвертеров (без терминатора в результате;
// при политике FAIL — пустой вектор, как пустая C-строка)
// =====================================================================

/// UTF-8 -> `Vec<u16>` без завершающего нуля. Худший случай — один
/// u16 на байт входа, буфер `len + 1` покрывает любой вход этой
/// конвертации (CESU-8: 6 байт -> 2 элемента).
pub fn utf8_to_utf16_vec(pUTF8: &[u8], ePolicy: EStringConvertErrorPolicy) -> Vec<uchar16> {
    let mut dest = vec![0u16; pUTF8.len() + 1];
    let cub = (dest.len() * 2) as i32;
    let n = Q_UTF8ToUTF16(pUTF8, &mut dest, cub, ePolicy);
    if n <= 0 {
        return Vec::new();
    }
    dest.truncate((n / 2 - 1) as usize);
    dest
}

/// UTF-16 -> `Vec<u8>` без завершающего нуля (худший случай — 4 байта
/// на элемент входа).
pub fn utf16_to_utf8_vec(pUTF16: &[uchar16], ePolicy: EStringConvertErrorPolicy) -> Vec<u8> {
    let mut dest = vec![0u8; pUTF16.len() * 4 + 4];
    let cub = dest.len() as i32;
    let n = Q_UTF16ToUTF8(pUTF16, &mut dest, cub, ePolicy);
    if n <= 0 {
        return Vec::new();
    }
    dest.truncate((n - 1) as usize);
    dest
}

/// UTF-16 -> `String` через [`utf16_to_utf8_vec`]; выход конвертера
/// всегда валидный UTF-8 (декодеры подменяют ошибки на `'?'`),
/// `from_utf8_lossy` — только страховка нарушением инварианта.
pub fn utf16_to_string(pUTF16: &[uchar16], ePolicy: EStringConvertErrorPolicy) -> String {
    String::from_utf8_lossy(&utf16_to_utf8_vec(pUTF16, ePolicy)).into_owned()
}

// =====================================================================
// Валидация / длина / продвижение по UTF-8 (cpp:378-429)
// =====================================================================

/// C++: `Q_UnicodeValidate` (`unicode_strtools.cpp:382-396`).
/// CESU-8 (6 байт одним символом) считается невалидным UTF-8.
pub fn Q_UnicodeValidate(pUTF8: &[u8]) -> qboolean {
    let mut pos = 0usize;
    while pos < pUTF8.len() && pUTF8[pos] != 0 {
        let mut b_error = false;
        let mut u_val: uchar32 = 0;
        let n_char_size = Q_UTF8ToUChar32(&pUTF8[pos..], &mut u_val, &mut b_error);
        if b_error || n_char_size == 6 {
            return 0;
        }
        pos += n_char_size.max(1) as usize;
    }
    1
}

/// C++: `Q_UnicodeLength` (`unicode_strtools.cpp:399-414`) — число
/// символов до первого нуля (CESU-8 считается одним символом).
pub fn Q_UnicodeLength(pUTF8: &[u8]) -> i32 {
    let mut n_chars = 0i32;
    let mut pos = 0usize;
    while pos < pUTF8.len() && pUTF8[pos] != 0 {
        let mut b_error = false;
        let mut u_val: uchar32 = 0;
        pos += Q_UTF8ToUChar32(&pUTF8[pos..], &mut u_val, &mut b_error).max(1) as usize;
        n_chars += 1;
    }
    n_chars
}

/// C++: `Q_UnicodeAdvance` (`unicode_strtools.cpp:417-429`); в C
/// возвращает указатель, здесь — смещение в байтах от начала среза.
/// При `nChars <= 0` возвращает 0; дальше конца строки не уходит.
pub fn Q_UnicodeAdvance(pUTF8: &[u8], nChars: i32) -> usize {
    let mut pos = 0usize;
    let mut remaining = nChars;
    while remaining > 0 && pos < pUTF8.len() && pUTF8[pos] != 0 {
        let mut b_error = false;
        let mut u_val: uchar32 = 0;
        pos += Q_UTF8ToUChar32(&pUTF8[pos..], &mut u_val, &mut b_error).max(1) as usize;
        remaining -= 1;
    }
    pos
}

/// C++: `Q_UnicodeRepair` (`unicode_strtools.cpp:670-673`) —
/// in-place конвертация UTF-8 -> UTF-8 с политикой SKIP и лимитом
/// `cubDest = 65535` байт, как в оригинале. Возврат — байты,
/// включая завершающий нуль. Пишет в тот же срез; позиция записи
/// никогда не обгоняет чтения (перекодировка не длиннее входа).
/// Срез должен включать место под терминатор (как C-буфер с `\0`).
pub fn Q_UnicodeRepair(pUTF8: &mut [u8]) -> i32 {
    if pUTF8.is_empty() {
        return 0;
    }
    // nMaxOut шаблона: 65535 / 1 - 1, дополнительно ограничен срезом.
    let n_max_out = 65534i32.min(pUTF8.len() as i32 - 1);
    if n_max_out <= 0 {
        return 0;
    }
    let mut read = 0usize;
    let mut write: i32 = 0;
    while read < pUTF8.len() && pUTF8[read] != 0 {
        let mut b_err = false;
        let mut u_val: uchar32 = 0;
        let consumed = Q_UTF8ToUChar32(&pUTF8[read..], &mut u_val, &mut b_err);
        let n_out_elems = Q_UChar32ToUTF8Len(u_val);
        if n_out_elems + write > n_max_out {
            break;
        }
        write += Q_UChar32ToUTF8(u_val, &mut pUTF8[write as usize..]);
        if b_err {
            // STRINGCONVERT_SKIP: вычесть только что записанное.
            write -= n_out_elems;
        }
        read += consumed.max(1) as usize;
    }
    pUTF8[write as usize] = 0;
    write + 1
}

/// [`Q_UnicodeRepair`] для `String`: байты копируются в буфер,
/// после ремонта строка урезается по первому нулю (C-семантика
/// `strlen` — внутренняя `\0` в Rust-`String` обрежет хвост).
/// Возвращает байты, включая терминатор (как C-функция).
pub fn q_unicode_repair_string(pUTF8: &mut String) -> usize {
    let mut bytes = pUTF8.as_bytes().to_vec();
    bytes.push(0); // C-буфер обязан иметь место под терминатор
    let n = Q_UnicodeRepair(&mut bytes);
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    *pUTF8 = String::from_utf8_lossy(&bytes[..end]).into_owned();
    n.max(0) as usize
}

// =====================================================================
// Mean-space / deprecated (cpp:505-574)
// =====================================================================

/// C++: `Q_IsMeanSpaceW` (`unicode_strtools.cpp:514-549`; объявление
/// в заголовке закомментировано и имеет там `uchar16`, определение
/// принимает `uchar32` — портировано определение).
pub fn Q_IsMeanSpaceW(wch: uchar32) -> bool {
    matches!(
        wch,
        0x0082
            | 0x0083
            | 0x00A0
            | 0x034F
            | 0x2000
            | 0x2001
            | 0x2002
            | 0x2003
            | 0x2004
            | 0x2005
            | 0x2006
            | 0x2007
            | 0x2008
            | 0x2009
            | 0x200A
            | 0x200B
            | 0x200C
            | 0x200D
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x2060
            | 0xFEFF
            | 0xFFFC
    )
}

/// C++: `Q_IsDeprecatedW` (`unicode_strtools.cpp:552-574`) —
/// управляющие bidi-символы embedding/override/pop.
pub fn Q_IsDeprecatedW(wch: uchar16) -> bool {
    matches!(
        wch,
        0x202A | 0x202B | 0x202C | 0x202D | 0x202E | 0x206A | 0x206B | 0x206C | 0x206D | 0x206E
            | 0x206F
    )
}

// =====================================================================
// Зачистка непечатного / пробелов (cpp:576-659)
// =====================================================================

/// C++: `StripUnprintableWorker` (`unicode_strtools.cpp:614-634`):
/// in-place компакция элементов до первого нуля; остаются элементы
/// `>= 0x20`, не deprecated и не `0x2026` (многоточие). После компакции
/// пишется нуль; хвост за ним не затирается (как в C — там остаются
/// старые копии). `pbStrippedAny` = убрано хоть что-то.
/// В C возвращает указатель на начало буфера; здесь — число
/// сохранённых элементов (без терминатора).
pub fn StripUnprintableWorker(pwch: &mut [uchar16], pbStrippedAny: &mut bool) -> usize {
    let mut src = 0usize;
    let mut dst = 0usize;
    while src < pwch.len() && pwch[src] != 0 {
        let cc = pwch[src];
        if cc >= 0x20 && !Q_IsDeprecatedW(cc) && cc != 0x2026 {
            pwch[dst] = cc;
            dst += 1;
        }
        src += 1;
    }
    if dst < pwch.len() {
        pwch[dst] = 0;
    }
    *pbStrippedAny = src != dst;
    dst
}

/// C++: `StripWhitespaceWorker` (`unicode_strtools.cpp:585-611`,
/// в C++ — `static`, здесь приватная): затирает нулями хвостовые
/// пробелы (включая mean-space) в пределах первых `cchLength`
/// элементов и возвращает смещение первого непробельного элемента
/// (вперёд идут только `iswspace`, mean-space спереди не режется —
/// асимметрия оригинала сохранена).
fn strip_whitespace_worker_with(
    pwch: &mut [uchar16],
    cchLength: i32,
    pbStrippedWhitespace: &mut bool,
    clf: &dyn WideCharClassifier,
) -> usize {
    *pbStrippedWhitespace = false;

    let mut pwch_end = (cchLength as isize).min(pwch.len() as isize);
    loop {
        pwch_end -= 1;
        if pwch_end < 0 {
            break;
        }
        let idx = pwch_end as usize;
        if !clf.is_wide_space(pwch[idx] as u32) && !Q_IsMeanSpaceW(pwch[idx] as uchar32) {
            break;
        }
        pwch[idx] = 0;
        *pbStrippedWhitespace = true;
    }

    let mut begin: isize = 0;
    while begin < pwch_end {
        if !clf.is_wide_space(pwch[begin as usize] as u32) {
            break;
        }
        *pbStrippedWhitespace = true;
        begin += 1;
    }
    begin.max(0) as usize
}

fn strip_unprintable_and_space_impl(
    pch: &mut [u8],
    clf: &dyn WideCharClassifier,
) -> qboolean {
    let cch = pch.iter().position(|&b| b == 0).unwrap_or(pch.len()) as i32;
    let cub_dest = (cch + 1) * 2;
    let mut pwch_alloced = vec![0u16; (cch + 1).max(0) as usize];

    let mut b_stripped_any = false;
    let mut b_stripped_whitespace = false;

    // В C++: Q_UTF8ToUTF16(..., _STRINGCONVERTFLAG_ASSERT) >> 1.
    // Бит ASSERT (4) в шаблоне не обрабатывается -> поведение REPLACE.
    let cwch = ((Q_UTF8ToUTF16(
        &pch[..cch.max(0) as usize],
        &mut pwch_alloced,
        cub_dest,
        EStringConvertErrorPolicy::_STRINGCONVERTFLAG_ASSERT,
    ) as u32)
        >> 1) as i32;
    StripUnprintableWorker(&mut pwch_alloced, &mut b_stripped_any);
    let start = strip_whitespace_worker_with(
        &mut pwch_alloced,
        cwch - 1,
        &mut b_stripped_whitespace,
        clf,
    );
    if b_stripped_whitespace || b_stripped_any {
        // В C++: Q_UTF16ToUTF8(pwch, pch, cch, STRINGCONVERT_ASSERT_REPLACE).
        Q_UTF16ToUTF8(
            &pwch_alloced[start..],
            pch,
            cch,
            EStringConvertErrorPolicy::STRINGCONVERT_ASSERT_REPLACE,
        );
    }

    // Квирк оригинала: возвращается только bStrippedAny.
    b_stripped_any as qboolean
}

/// C++: `Q_StripUnprintableAndSpace` (`unicode_strtools.cpp:637-659`)
/// с классификатором пробелов по умолчанию. Работает in-place над
/// байтами до первого нуля; возвращает `bStrippedAny` как `qboolean`
/// (как в C — зачистка пробелов в возвращаемое значение не входит).
pub fn Q_StripUnprintableAndSpace(pch: &mut [u8]) -> qboolean {
    strip_unprintable_and_space_impl(pch, &DefaultWideCharClassifier)
}

/// [`Q_StripUnprintableAndSpace`] с явным классификатором пробелов.
pub fn q_strip_unprintable_and_space_with(
    pch: &mut [u8],
    clf: &dyn WideCharClassifier,
) -> qboolean {
    strip_unprintable_and_space_impl(pch, clf)
}

/// [`Q_StripUnprintableAndSpace`] для `String`: тот же C-цикл
/// `strlen`-семантики — строка урезается по первому нулю;
/// возврат — был ли убран непечатный символ.
pub fn q_strip_unprintable_and_space_string(pch: &mut String) -> bool {
    let mut bytes = pch.as_bytes().to_vec();
    let stripped = Q_StripUnprintableAndSpace(&mut bytes) != 0;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    *pch = String::from_utf8_lossy(&bytes[..end]).into_owned();
    stripped
}

// =====================================================================
// Wide-токенизатор (cpp:431-503)
// =====================================================================

fn advance_space_impl(start: &[WChar], clf: &dyn WideCharClassifier) -> usize {
    let mut pos = 0usize;
    while pos < start.len() && start[pos] != 0 && clf.is_wide_space(start[pos]) {
        pos += 1;
    }
    pos
}

/// C++: `Q_AdvanceSpace` (`unicode_strtools.cpp:431-437`); в C
/// возвращает указатель, здесь — смещение. Классификатор по умолчанию.
pub fn Q_AdvanceSpace(start: &[WChar]) -> usize {
    advance_space_impl(start, &DefaultWideCharClassifier)
}

/// [`Q_AdvanceSpace`] с явным классификатором пробелов.
pub fn q_advance_space_with(start: &[WChar], clf: &dyn WideCharClassifier) -> usize {
    advance_space_impl(start, clf)
}

fn read_utoken_impl(
    start: &[WChar],
    token: &mut [WChar],
    tokenBufferSize: i32,
    quoted: &mut bool,
    clf: &dyn WideCharClassifier,
) -> usize {
    let mut pos = advance_space_impl(start, clf);
    *quoted = false;
    if token.is_empty() {
        // В C безусловная запись *token = 0 при пустом буфере — UB;
        // здесь просто возвращаем позицию после пробелов.
        return pos;
    }
    token[0] = 0;

    if pos >= start.len() || start[pos] == 0 {
        return pos;
    }

    // В C token обязан иметь ёмкость >= tokenBufferSize; срез
    // ограничивает сверху (запись за буфер в C была бы UB).
    let limit = tokenBufferSize.min(token.len() as i32);
    let mut count: i32 = 0;

    if start[pos] == '"' as WChar {
        *quoted = true;
        pos += 1;
        while pos < start.len()
            && start[pos] != 0
            && start[pos] != '"' as WChar
            && count < limit - 1
        {
            let next = start.get(pos + 1).copied().unwrap_or(0);
            if start[pos] == '\\' as WChar && next == 'n' as WChar {
                pos += 1;
                token[count as usize] = '\n' as WChar;
            } else if start[pos] == '\\' as WChar && next == '"' as WChar {
                pos += 1;
                token[count as usize] = '"' as WChar;
            } else {
                token[count as usize] = start[pos];
            }
            pos += 1;
            count += 1;
        }
        if pos < start.len() && start[pos] == '"' as WChar {
            pos += 1;
        }
    } else {
        while pos < start.len()
            && start[pos] != 0
            && !clf.is_wide_space(start[pos])
            && count < limit - 1
        {
            token[count as usize] = start[pos];
            pos += 1;
            count += 1;
        }
    }

    token[count as usize] = 0;
    pos
}

/// C++: `Q_ReadUToken` (`unicode_strtools.cpp:439-503`); в C возвращает
/// указатель на остаток входа, здесь — смещение. Кавычки, `\n` -> LF и
/// `\"` -> `"` обрабатываются только внутри кавычек; усечение по
/// `tokenBufferSize` (макс. `tokenBufferSize - 1` символов + нуль).
/// Классификатор пробелов по умолчанию.
pub fn Q_ReadUToken(
    start: &[WChar],
    token: &mut [WChar],
    tokenBufferSize: i32,
    quoted: &mut bool,
) -> usize {
    read_utoken_impl(start, token, tokenBufferSize, quoted, &DefaultWideCharClassifier)
}

/// [`Q_ReadUToken`] с явным классификатором пробелов.
pub fn q_read_utoken_with(
    start: &[WChar],
    token: &mut [WChar],
    tokenBufferSize: i32,
    quoted: &mut bool,
    clf: &dyn WideCharClassifier,
) -> usize {
    read_utoken_impl(start, token, tokenBufferSize, quoted, clf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use EStringConvertErrorPolicy::*;

    // CESU-8 для U+1F600: суррогатная пара D83D DE00 в UTF-8.
    const CESU_EMOJI: [u8; 6] = [0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80];
    const EMOJI_UTF8: [u8; 4] = [0xF0, 0x9F, 0x98, 0x80];

    #[test]
    fn valid_uchar32_bounds() {
        assert!(Q_IsValidUChar32(0x41));
        assert!(Q_IsValidUChar32(0xFFFD));
        assert!(Q_IsValidUChar32(0x10FFFD));
        // 0x10FFFF оканчивается на FFFF -> невалиден по правилу (uVal & 0xFFFF) < 0xFFFE.
        assert!(!Q_IsValidUChar32(0x10FFFF));
        assert!(!Q_IsValidUChar32(0x110000));
        assert!(!Q_IsValidUChar32(0xD800));
        assert!(!Q_IsValidUChar32(0xDFFF));
        assert!(!Q_IsValidUChar32(0xFFFE));
        assert!(!Q_IsValidUChar32(0xFFFF));
        assert!(!Q_IsValidUChar32(0xFDD0));
        assert!(!Q_IsValidUChar32(0xFDEF));
        assert!(Q_IsValidUChar32(0xFDCF));
    }

    #[test]
    fn utf8_encoder_exact_bytes_and_lens() {
        let mut buf = [0u8; 4];
        assert_eq!(Q_UChar32ToUTF8(0x41, &mut buf), 1);
        assert_eq!(&buf[..1], b"A");
        assert_eq!(Q_UChar32ToUTF8(0xE9, &mut buf), 2);
        assert_eq!(&buf[..2], &[0xC3, 0xA9]);
        assert_eq!(Q_UChar32ToUTF8(0x20AC, &mut buf), 3);
        assert_eq!(&buf[..3], &[0xE2, 0x82, 0xAC]);
        assert_eq!(Q_UChar32ToUTF8(0x1F600, &mut buf), 4);
        assert_eq!(&buf[..4], &EMOJI_UTF8);

        assert_eq!(Q_UChar32ToUTF8Len(0x7F), 1);
        assert_eq!(Q_UChar32ToUTF8Len(0x80), 2);
        assert_eq!(Q_UChar32ToUTF8Len(0x7FF), 2);
        assert_eq!(Q_UChar32ToUTF8Len(0x800), 3);
        assert_eq!(Q_UChar32ToUTF8Len(0xFFFF), 3);
        assert_eq!(Q_UChar32ToUTF8Len(0x10000), 4);
    }

    #[test]
    fn utf16_utf32_encoders_surrogate_pair() {
        let mut buf16 = [0u16; 2];
        assert_eq!(Q_UChar32ToUTF16(0x1F600, &mut buf16), 2);
        assert_eq!(buf16, [0xD83D, 0xDE00]);
        assert_eq!(Q_UChar32ToUTF16(0x41, &mut buf16), 1);
        assert_eq!(buf16[0], 0x41);
        assert_eq!(Q_UChar32ToUTF16Len(0xFFFF), 1);
        assert_eq!(Q_UChar32ToUTF16Len(0x10000), 2);

        let mut buf32 = [0u32; 2];
        assert_eq!(Q_UChar32ToUTF32(0x1F600, &mut buf32), 2);
        assert_eq!(buf32, [0xD83D, 0xDE00]);
        assert_eq!(Q_UChar32ToUTF32Len(0x41), 1);
    }

    #[test]
    fn utf8_decoder_sequences_and_errors() {
        let mut v = 0u32;
        let mut e = false;
        assert_eq!(Q_UTF8ToUChar32(b"A", &mut v, &mut e), 1);
        assert_eq!((v, e), (0x41, false));
        assert_eq!(Q_UTF8ToUChar32(&[0xC3, 0xA9], &mut v, &mut e), 2);
        assert_eq!((v, e), (0xE9, false));
        assert_eq!(Q_UTF8ToUChar32(&[0xE2, 0x82, 0xAC], &mut v, &mut e), 3);
        assert_eq!((v, e), (0x20AC, false));
        assert_eq!(Q_UTF8ToUChar32(&EMOJI_UTF8, &mut v, &mut e), 4);
        assert_eq!((v, e), (0x1F600, false));

        // CESU-8: суррогатная пара одним 6-байтным символом.
        assert_eq!(Q_UTF8ToUChar32(&CESU_EMOJI, &mut v, &mut e), 6);
        assert_eq!((v, e), (0x1F600, false));

        // Overlong: значение ниже минимума -> ошибка, съедено 2.
        assert_eq!(Q_UTF8ToUChar32(&[0xC0, 0x80], &mut v, &mut e), 2);
        assert_eq!((v, e), (63, true));
        // Плохой lead -> ошибка, съеден 1 байт.
        assert_eq!(Q_UTF8ToUChar32(&[0xFF, 0x41], &mut v, &mut e), 1);
        assert_eq!((v, e), (63, true));
        // Не-continuation второй байт -> ошибка, съеден 1 байт.
        assert_eq!(Q_UTF8ToUChar32(&[0xC3, b'A'], &mut v, &mut e), 1);
        assert_eq!((v, e), (63, true));
        // Не-continuation третий байт -> ошибка, съедено 2.
        assert_eq!(Q_UTF8ToUChar32(&[0xE2, 0x8B, b'A'], &mut v, &mut e), 2);
        assert_eq!((v, e), (63, true));
        // Одиночный high-surrogate в 3 байтах (не CESU-пара) -> ошибка.
        assert_eq!(Q_UTF8ToUChar32(&[0xED, 0xA0, 0x80], &mut v, &mut e), 3);
        assert_eq!((v, e), (63, true));
        // За пределами 0x10FFFF -> ошибка, съедено 4.
        assert_eq!(Q_UTF8ToUChar32(&[0xF4, 0x90, 0x80, 0x80], &mut v, &mut e), 4);
        assert_eq!((v, e), (63, true));
        // Пустой срез == терминатор 0 из C.
        assert_eq!(Q_UTF8ToUChar32(&[], &mut v, &mut e), 1);
        assert_eq!((v, e), (0, false));
    }

    #[test]
    fn utf16_decoder_and_signed_promotion_quirk() {
        let mut v = 0u32;
        let mut e = false;
        // Корректная пара.
        assert_eq!(Q_UTF16ToUChar32(&[0xD83D, 0xDE00], &mut v, &mut e), 2);
        assert_eq!((v, e), (0x1F600, false));
        // Одиночный low-surrogate -> '?', съеден 1.
        assert_eq!(Q_UTF16ToUChar32(&[0xDC00, 0x41], &mut v, &mut e), 1);
        assert_eq!((v, e), (63, true));
        // High-surrogate + элемент >= 0xE000 -> '?', съеден 1.
        assert_eq!(Q_UTF16ToUChar32(&[0xD800, 0xE000], &mut v, &mut e), 1);
        assert_eq!((v, e), (63, true));
        // Квирк C: high-surrogate + 'A' комбинируется (signed int),
        // значение 0x41 + ((0xD800-55287)<<10) = 0x2441, без ошибки.
        assert_eq!(Q_UTF16ToUChar32(&[0xD800, 0x41], &mut v, &mut e), 2);
        assert_eq!((v, e), (0x2441, false));
        // Тот же квирк без второго элемента (|=0, как терминатор):
        // 0 + ((0xD800-55287)<<10) = 0x2400.
        assert_eq!(Q_UTF16ToUChar32(&[0xD800], &mut v, &mut e), 2);
        assert_eq!((v, e), (0x2400, false));
    }

    #[test]
    fn utf32_decoder_unsigned_contrast() {
        let mut v = 0u32;
        let mut e = false;
        assert_eq!(Q_UTF32ToUChar32(&[0xD83D, 0xDE00], &mut v, &mut e), 2);
        assert_eq!((v, e), (0x1F600, false));
        // В отличие от UTF-16-версии, unsigned-арифметика даёт '?' на 1 элементе.
        assert_eq!(Q_UTF32ToUChar32(&[0xD800, 0x41], &mut v, &mut e), 1);
        assert_eq!((v, e), (63, true));
        assert_eq!(Q_UTF32ToUChar32(&[0x41], &mut v, &mut e), 1);
        assert_eq!((v, e), (0x41, false));
    }

    #[test]
    fn converters_roundtrip_and_byte_counts() {
        // "Aé€😀" + терминатор на входе.
        let src: [u8; 11] = [0x41, 0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xF0, 0x9F, 0x98, 0x80, 0];
        let mut u16buf = [0u16; 16];
        let n = Q_UTF8ToUTF16(&src, &mut u16buf, 32, STRINGCONVERT_REPLACE);
        assert_eq!(n, 12); // (5 элементов + терминатор) * 2
        assert_eq!(&u16buf[..6], &[0x41, 0xE9, 0x20AC, 0xD83D, 0xDE00, 0]);

        let mut back = [0u8; 32];
        let n = Q_UTF16ToUTF8(&u16buf, &mut back, 32, STRINGCONVERT_REPLACE);
        assert_eq!(n, 11); // 10 байт + терминатор
        assert_eq!(&back[..11], &src);

        // Квирк C: UTF-32 приёмник хранит астральные символы суррогатной
        // парой из двух u32-элементов (Q_UChar32ToUTF32), поэтому 5+терминатор.
        let mut u32buf = [0u32; 16];
        let n = Q_UTF8ToUTF32(&src, &mut u32buf, 64, STRINGCONVERT_REPLACE);
        assert_eq!(n, 24); // (5 элементов + терминатор) * 4
        assert_eq!(&u32buf[..6], &[0x41, 0xE9, 0x20AC, 0xD83D, 0xDE00, 0]);

        let n = Q_UTF16ToUTF32(&u16buf, &mut u32buf, 64, STRINGCONVERT_REPLACE);
        assert_eq!(n, 24);
        assert_eq!(&u32buf[..6], &[0x41, 0xE9, 0x20AC, 0xD83D, 0xDE00, 0]);

        let mut back8 = [0u8; 32];
        let n = Q_UTF32ToUTF8(&u32buf, &mut back8, 32, STRINGCONVERT_REPLACE);
        assert_eq!(n, 11);
        assert_eq!(&back8[..11], &src);

        let mut back16 = [0u16; 16];
        let n = Q_UTF32ToUTF16(&u32buf, &mut back16, 32, STRINGCONVERT_REPLACE);
        assert_eq!(n, 12);
        assert_eq!(&back16[..6], &[0x41, 0xE9, 0x20AC, 0xD83D, 0xDE00, 0]);
    }

    #[test]
    fn converter_error_policies() {
        let src: [u8; 4] = [0x41, 0xFF, 0x42, 0];
        let mut dest = [0xEEu16; 8];

        let n = Q_UTF8ToUTF16(&src, &mut dest, 16, STRINGCONVERT_REPLACE);
        assert_eq!(n, 8);
        assert_eq!(&dest[..4], &[0x41, 63, 0x42, 0]);

        dest = [0xEEu16; 8];
        let n = Q_UTF8ToUTF16(&src, &mut dest, 16, STRINGCONVERT_SKIP);
        assert_eq!(n, 6);
        assert_eq!(&dest[..3], &[0x41, 0x42, 0]);

        dest = [0xEEu16; 8];
        let n = Q_UTF8ToUTF16(&src, &mut dest, 16, STRINGCONVERT_FAIL);
        assert_eq!(n, 0);
        assert_eq!(dest[0], 0);
        assert_eq!(dest[1], 63); // '?' был записан до проверки FAIL

        // ASSERT_REPLACE (бит 4) = REPLACE; ASSERT_SKIP (5) = SKIP;
        // ASSERT_FAIL (6) = FAIL.
        dest = [0xEEu16; 8];
        assert_eq!(
            Q_UTF8ToUTF16(&src, &mut dest, 16, STRINGCONVERT_ASSERT_REPLACE),
            8
        );
        dest = [0xEEu16; 8];
        assert_eq!(Q_UTF8ToUTF16(&src, &mut dest, 16, STRINGCONVERT_ASSERT_SKIP), 6);
        dest = [0xEEu16; 8];
        assert_eq!(Q_UTF8ToUTF16(&src, &mut dest, 16, STRINGCONVERT_ASSERT_FAIL), 0);
        assert_eq!(dest[0], 0);

        assert_eq!(EStringConvertErrorPolicy::from_bits(5), Some(STRINGCONVERT_ASSERT_SKIP));
        assert_eq!(EStringConvertErrorPolicy::from_bits(3), None);
        assert_eq!(EStringConvertErrorPolicy::_STRINGCONVERTFLAG_ASSERT.bits(), 4);
    }

    #[test]
    fn converter_truncation() {
        let src = b"ABCDE\0";
        let mut dest = [0xEEu16; 3];
        // cubDest=6 -> nMaxOut=2: влезают 'A','B' + терминатор.
        let n = Q_UTF8ToUTF16(src, &mut dest, 6, STRINGCONVERT_REPLACE);
        assert_eq!(n, 6);
        assert_eq!(dest, [0x41, 0x42, 0]);

        // Приёмник в 1 элемент: nMaxOut=0 -> 0, буфер не тронут.
        let mut tiny = [0xEEu16; 1];
        assert_eq!(Q_UTF8ToUTF16(src, &mut tiny, 2, STRINGCONVERT_REPLACE), 0);
        assert_eq!(tiny, [0xEE]);

        // Пустой вход -> сразу терминатор, возврат = размер элемента.
        let mut empty_dest = [0xEEu16; 4];
        assert_eq!(Q_UTF8ToUTF16(&[0], &mut empty_dest, 8, STRINGCONVERT_REPLACE), 2);
        assert_eq!(empty_dest[0], 0);
    }

    #[test]
    fn validate_length_advance_and_v_wrapper() {
        assert_eq!(Q_UnicodeValidate("Aé€😀".as_bytes()), 1);
        assert_eq!(Q_UnicodeValidate(&[0x41, 0xFF, 0]), 0);
        assert_eq!(Q_UnicodeValidate(&[0xC0, 0x80, 0]), 0);
        // CESU-8 декодируется без ошибки, но валидация его запрещает.
        let mut cesu = CESU_EMOJI.to_vec();
        cesu.push(0);
        assert_eq!(Q_UnicodeValidate(&cesu), 0);

        assert_eq!(Q_UnicodeLength("Aé€".as_bytes()), 3);
        assert_eq!(Q_UnicodeLength(&CESU_EMOJI), 1);
        assert_eq!(Q_UnicodeLength(&[0x41, 0, 0x42]), 1);

        let s = "Aé€x".as_bytes();
        assert_eq!(Q_UnicodeAdvance(s, 0), 0);
        assert_eq!(Q_UnicodeAdvance(s, 2), 3); // 'A' (1) + 'é' (2)
        assert_eq!(Q_UnicodeAdvance(s, 99), s.len());

        // V_UTF8ToUChar32 возвращает флаг ошибки (квирк оригинала).
        let mut v = 0u32;
        assert_eq!(V_UTF8ToUChar32(b"A", &mut v), 0);
        assert_eq!(v, 0x41);
        assert_eq!(V_UTF8ToUChar32(&[0xFF], &mut v), 1);
        assert_eq!(v, 63);
    }

    #[test]
    fn mean_space_and_deprecated_sets() {
        for w in [
            0x0082u32, 0x0083, 0x00A0, 0x034F, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005,
            0x2006, 0x2007, 0x2008, 0x2009, 0x200A, 0x200B, 0x200C, 0x200D, 0x2028, 0x2029, 0x202F,
            0x2060, 0xFEFF, 0xFFFC,
        ] {
            assert!(Q_IsMeanSpaceW(w), "{w:#06X} должен быть mean-space");
        }
        assert!(!Q_IsMeanSpaceW(0x20));
        assert!(!Q_IsMeanSpaceW(0x61));

        for w in [0x202Au16, 0x202B, 0x202C, 0x202D, 0x202E, 0x206A, 0x206B, 0x206C, 0x206D, 0x206E, 0x206F]
        {
            assert!(Q_IsDeprecatedW(w), "{w:#06X} должен быть deprecated");
        }
        assert!(!Q_IsDeprecatedW(0x2026));
        assert!(!Q_IsDeprecatedW(0x61));
    }

    #[test]
    fn strip_unprintable_worker_compaction() {
        let mut buf: Vec<u16> = vec![0x61, 0x202E, 0x62, 0x1F, 0x2026, 0x63, 0, 0x64];
        let mut stripped = false;
        let kept = StripUnprintableWorker(&mut buf, &mut stripped);
        assert_eq!(kept, 3);
        assert!(stripped);
        assert_eq!(&buf[..4], &[0x61, 0x62, 0x63, 0]);

        // DEL (0x7F) оригиналом сохраняется: проверка только >= 0x20.
        let mut buf2: Vec<u16> = vec![0x7F, 0x61, 0];
        let mut stripped2 = true;
        assert_eq!(StripUnprintableWorker(&mut buf2, &mut stripped2), 2);
        assert!(!stripped2);
    }

    #[test]
    fn strip_unprintable_and_space_cases() {
        // Только пробелы по краям: режутся, но возврат = strippedAny = 0.
        let mut s = b"  ab  ".to_vec();
        assert_eq!(Q_StripUnprintableAndSpace(&mut s), 0);
        assert_eq!(&s[..3], b"ab\0");

        // Квирк stale-буфера: при одновременно убранном непечатном
        // хвостовые пробелы НЕ режутся (сканер упирается в нуль после
        // компакции, длина наследуется исходная).
        let mut s2 = b"ab\x01  ".to_vec();
        assert_eq!(Q_StripUnprintableAndSpace(&mut s2), 1);
        assert_eq!(&s2[..], b"ab  \0");

        // Ведущий пробел + непечатный: ведущий режется (forward-скан).
        let mut s3 = b" \x01ab".to_vec();
        assert_eq!(Q_StripUnprintableAndSpace(&mut s3), 1);
        assert_eq!(&s3[..3], b"ab\0");

        // Ничего не режется — буфер не тронут.
        let mut s4 = b"abc".to_vec();
        assert_eq!(Q_StripUnprintableAndSpace(&mut s4), 0);
        assert_eq!(&s4[..], b"abc");

        // String-версия даёт тот же результат без stale-хвоста.
        let mut st = String::from("  ab  ");
        assert!(!q_strip_unprintable_and_space_string(&mut st));
        assert_eq!(st, "ab");
        let mut st2 = String::from("ab\u{1}  ");
        assert!(q_strip_unprintable_and_space_string(&mut st2));
        assert_eq!(st2, "ab  ");
    }

    #[test]
    fn unicode_repair_skips_invalid_in_place() {
        let mut buf: Vec<u8> = vec![b'a', 0xFF, b'b', 0xC0, 0x80, b'c', 0, 0xEE];
        let n = Q_UnicodeRepair(&mut buf);
        assert_eq!(n, 4);
        assert_eq!(&buf[..4], b"abc\0");

        // CESU-8 ремонтируется в настоящий 4-байтный UTF-8.
        let mut buf2: Vec<u8> = CESU_EMOJI.to_vec();
        buf2.push(0);
        assert_eq!(Q_UnicodeRepair(&mut buf2), 5);
        assert_eq!(&buf2[..5], &[0xF0, 0x9F, 0x98, 0x80, 0]);

        // Валидный текст не меняется.
        let mut buf3 = "héllo".as_bytes().to_vec();
        buf3.push(0);
        let orig = buf3.clone();
        assert_eq!(Q_UnicodeRepair(&mut buf3), (orig.len()) as i32);
        assert_eq!(buf3, orig);

        let mut st = String::from("aé");
        let n = q_unicode_repair_string(&mut st);
        assert_eq!(st, "aé");
        assert_eq!(n, 4); // 1 + 2 байта + терминатор
    }

    #[test]
    fn wide_tokenizer_quoted_unquoted_and_limits() {
        let w = |s: &str| -> Vec<WChar> {
            let mut v: Vec<WChar> = s.chars().map(|c| c as WChar).collect();
            v.push(0);
            v
        };

        // Пробелы + кавычки с \n -> LF.
        let input = w("  \"a\\nb\" rest");
        let mut token = [0xEEu32; 16];
        let mut quoted = false;
        let pos = Q_ReadUToken(&input, &mut token, 16, &mut quoted);
        assert!(quoted);
        assert_eq!(&token[..4], &['a' as WChar, '\n' as WChar, 'b' as WChar, 0]);
        assert_eq!(pos, 8); // после закрывающей кавычки

        // Экранированная кавычка внутри.
        let input2 = w("\"a\\\"b\" x");
        let pos2 = Q_ReadUToken(&input2, &mut token, 16, &mut quoted);
        assert!(quoted);
        assert_eq!(&token[..4], &['a' as WChar, '"' as WChar, 'b' as WChar, 0]);
        assert_eq!(pos2, 6);

        // Без кавычек: до пробела, backslash не обрабатывается.
        let input3 = w("abc\\ndef ghi");
        let pos3 = Q_ReadUToken(&input3, &mut token, 16, &mut quoted);
        assert!(!quoted);
        assert_eq!(&token[..8], &w("abc\\ndef")[..8]);
        assert_eq!(pos3, 8);

        // Усечение по tokenBufferSize: максимум size-1 символов,
        // позиция останавливается посреди токена.
        let input4 = w("abcdef");
        let mut small = [0xEEu32; 4];
        let pos4 = Q_ReadUToken(&input4, &mut small, 4, &mut quoted);
        assert_eq!(&small[..], &['a' as WChar, 'b' as WChar, 'c' as WChar, 0]);
        assert_eq!(pos4, 3);

        // Только пробелы -> пустой токен.
        let input5 = w("   ");
        let pos5 = Q_ReadUToken(&input5, &mut token, 16, &mut quoted);
        assert_eq!(token[0], 0);
        assert!(!quoted);
        assert_eq!(pos5, 3);
    }

    struct OnlySpaceAndTab;
    impl WideCharClassifier for OnlySpaceAndTab {
        fn is_wide_space(&self, w: u32) -> bool {
            matches!(w, 0x20 | 0x09)
        }
    }

    #[test]
    fn wide_classifier_trait_is_pluggable() {
        // По умолчанию NBSP — пробел; с кастомным классификатором — нет.
        let s: [WChar; 4] = [0xA0, 0x20, 0x61, 0];
        assert_eq!(Q_AdvanceSpace(&s), 2);
        assert_eq!(q_advance_space_with(&s, &OnlySpaceAndTab), 0);

        let s2: [WChar; 5] = [0x20, 0x09, 0xA0, 0x61, 0];
        assert_eq!(q_advance_space_with(&s2, &OnlySpaceAndTab), 2);
        assert_eq!(Q_AdvanceSpace(&s2), 3);
    }

    #[test]
    fn vec_and_string_helpers() {
        assert_eq!(
            utf8_to_utf16_vec(&[0x41, 0xFF, 0x42], STRINGCONVERT_REPLACE),
            vec![0x41, 63, 0x42]
        );
        assert_eq!(
            utf8_to_utf16_vec(&[0x41, 0xFF, 0x42], STRINGCONVERT_SKIP),
            vec![0x41, 0x42]
        );
        assert!(utf8_to_utf16_vec(&[0x41, 0xFF, 0x42], STRINGCONVERT_FAIL).is_empty());

        assert_eq!(
            utf16_to_string(&[0x41, 0xD83D, 0xDE00], STRINGCONVERT_REPLACE),
            "A😀"
        );
        assert_eq!(
            utf16_to_utf8_vec(&[0x41, 0xE9], STRINGCONVERT_REPLACE),
            vec![0x41, 0xC3, 0xA9]
        );
    }
}
