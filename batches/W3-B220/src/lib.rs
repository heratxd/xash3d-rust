//! Порт `xash3d/mainui/miniutl/utlstring.h` (685) + `utlstring.cpp` (545) —
//! `CUtlString`: обёртка вокруг `char*` с NULL-семантикой.
//!
//! Модель: `Option<Vec<u8>>`, `None` ≡ `m_pchString == NULL` (строка никогда
//! не задавалась / сброшена). `String()` в C++ никогда не возвращает NULL и
//! для NULL отдаёт `""` — здесь [`CUtlString::string`] для `None` отдаёт
//! пустой срез. Рабочая («C-строковая») часть буфера — байты до первого
//! `\0` включительно её не содержит; все операции длиной (`Length`,
//! `Append`, сравнения и т.д.) в оригинале идут через `strlen`/`strcmp`,
//! поэтому внутренняя часть после первого `\0` для них невидима —
//! сохранено через c-view (`c_view`).
//!
//! NULL vs пустая строка — различимое состояние: `IsValid() == false`
//! только при `None`. `SetValue("")`/`SetValue(NULL)` сбрасывают в `None`,
//! а вот преаллокация [`CUtlString::with_preallocated`], `SetDirect(.., 0)`
//! с ненулевым буфером и успешный `Replace` дают *валидную пустую* строку.
//!
//! Отклонения от C++ (все — места, где оригинал имеет UB/крэш):
//! - `Replace(target=NULL)` в C++ зовёт `V_strlen(NULL)` до проверки на NULL
//!   (UB), `Replace("")` зацикливается (шаг по хиту `+ 0`). Здесь оба случая
//!   возвращают 0. `AppendRepeat` с отрицательным `cCount` в C++ превращает
//!   счётчик в огромный `size_t`; здесь отрицательный clamp'ится в 0.
//! - `operator==/…` с NULL `const char*` — `strcmp(s, NULL)` (UB); здесь
//!   NULL трактуется как `""` (как `String()`).
//! - `Append(ptr, cbLen)` при `cbLen > strlen(ptr)` читает за пределы
//!   буфера; здесь длина clamp'ится до доступных байт среза.
//! - `Format`/`AppendFormat` (va_list) заменены на
//!   [`CUtlString::format_with`]/[`CUtlString::append_format_with`],
//!   принимающие `fmt::Arguments` (макросы `utl_format!`/`utl_append_format!`).
//!   C-printf-спецификации не поддерживаются.
//! - `Access()`/`DetachRawPtr()`/`SetPtr()` в C++ работают с голым `char*`
//!   (включая терминирующий `\0` и неинициализированную преаллокацию);
//!   здесь это `Option<&[u8]>`/`Option<Vec<u8>>` без терминатора, а преаллокация
//!   заполнена нулями.
//! - `TruncateUTF8*`: чтение continuation-байт за концом буфера в C++ — UB на
//!   обрезанных последовательностях в самом конце строки; здесь отсутствующий
//!   байт читается как 0 (проверка предсказуемо проваливается). Кап по байтам
//!   в оригинале применяется только к началу символа (см.
//!   [`CUtlString::truncate_utf8_internal`]).
//! - `HashString*` зовёт внешний `MurmurHash3_32` (в дереве исходников его
//!   реализации нет); здесь — канонический MurmurHash3 x86_32 с seed 1047,
//!   caseless-вариант подаёт байты в ASCII-lowercase.
//! - `Validate` (только под `DBGFLAG_VALIDATE`, внешний `CValidator`) не портирован.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::AddAssign;

/// `k_cchMaxString` (utlstring.h:23): максимум длины строки.
pub const K_CCH_MAX_STRING: u32 = 0x7fff_0000;

const K_CCH_MAX_STRING_USIZE: usize = K_CCH_MAX_STRING as usize;

fn assert_string_too_long() {
    panic!("Assertion failed: length > k_cchMaxString");
}

/// C-строковая часть буфера: до первого `\0` (семантика `strlen`).
fn c_view(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    &bytes[..end]
}

/// `isspace()` в «C»-локали для байта с высоким битом — false.
fn is_space_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

fn eq_caseless(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(&x, &y)| x.eq_ignore_ascii_case(&y))
}

/// `V_strnicmp` (ASCII, «C»-локаль) между двумя c-view.
fn cmp_caseless(a: &[u8], b: &[u8]) -> Ordering {
    let a = c_view(a);
    let b = c_view(b);
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (a[i].to_ascii_lowercase(), b[i].to_ascii_lowercase());
        match x.cmp(&y) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    a.len().cmp(&b.len())
}

/// Подстрока в c-view `hay`, `strstr`/`V_stristr`: пустая игла → `Some(0)`.
fn find_subslice(hay: &[u8], needle: &[u8], caseless: bool) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| {
        if caseless {
            eq_caseless(&hay[i..i + needle.len()], needle)
        } else {
            &hay[i..i + needle.len()] == needle
        }
    })
}

/// MurmurHash3 x86_32 (канонический; seed для `HashString` — 1047).
fn murmur_hash3_32(data: &[u8], seed: u32, caseless: bool) -> u32 {
    const C1: u32 = 0xcc9e_2d51;
    const C2: u32 = 0x1b87_3593;
    let byte_at = |i: usize| -> u32 {
        let b = data[i];
        if caseless {
            b.to_ascii_lowercase() as u32
        } else {
            b as u32
        }
    };
    let mut h = seed;
    let nblocks = data.len() / 4;
    for block in 0..nblocks {
        let base = block * 4;
        let mut k = byte_at(base)
            | (byte_at(base + 1) << 8)
            | (byte_at(base + 2) << 16)
            | (byte_at(base + 3) << 24);
        k = k.wrapping_mul(C1);
        k = k.rotate_left(15);
        k = k.wrapping_mul(C2);
        h ^= k;
        h = h.rotate_left(13);
        h = h.wrapping_mul(5).wrapping_add(0xe654_6b64);
    }
    let tail = data.len() % 4;
    if tail > 0 {
        let base = nblocks * 4;
        let mut k: u32 = 0;
        for i in (0..tail).rev() {
            k ^= byte_at(base + i) << (8 * i);
        }
        k = k.wrapping_mul(C1);
        k = k.rotate_left(15);
        k = k.wrapping_mul(C2);
        h ^= k;
    }
    h ^= data.len() as u32;
    // fmix32
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h
}

//-----------------------------------------------------------------------------
// CUtlString (utlstring.h:33-160)
//-----------------------------------------------------------------------------

/// Порт `CUtlString`: владение C-строкой, `None` ≡ NULL-указатель.
#[derive(Debug, Default)]
pub struct CUtlString {
    m_pch_string: Option<Vec<u8>>,
}

impl CUtlString {
    /// `CUtlString()`: NULL, невалидная строка.
    pub fn new() -> Self {
        CUtlString { m_pch_string: None }
    }

    /// `CUtlString(size_t nPreallocateBytes)`: при `n > 0` — валидный
    /// пустой буфер на `n` байт (здесь payload — `n-1` нулевых байт);
    /// при `n == 0` — NULL.
    pub fn with_preallocated(n_preallocate_bytes: usize) -> Self {
        if n_preallocate_bytes > 0 {
            if n_preallocate_bytes > K_CCH_MAX_STRING_USIZE {
                assert_string_too_long();
            }
            CUtlString {
                m_pch_string: Some(vec![0u8; n_preallocate_bytes - 1]),
            }
        } else {
            CUtlString::new()
        }
    }

    /// `CUtlString(const char*)` → `SetValue`: `None` и пустая (или
    /// начинающаяся с `\0`) строка дают NULL.
    pub fn from_cstr(pch_string: Option<&[u8]>) -> Self {
        let mut s = CUtlString::new();
        s.set_value(pch_string);
        s
    }

    /// То же для `&str` (`None` ≡ NULL).
    pub fn from_cstr_str(pch_string: Option<&str>) -> Self {
        Self::from_cstr(pch_string.map(|s| s.as_bytes()))
    }

    /// Копирующий конструктор `CUtlString(const CUtlString&)`: идёт через
    /// `SetValue(src.String())`, поэтому валидная пустая строка копируется
    /// в NULL (как в C++).
    pub fn from_utl_string(src: &CUtlString) -> Self {
        Self::from_cstr(Some(src.string()))
    }

    /// `IsValid()`: указатель не NULL.
    pub fn is_valid(&self) -> bool {
        self.m_pch_string.is_some()
    }

    /// `String()`/`Get()`: никогда не NULL; для NULL — пустой срез;
    /// для валидной строки — c-view (до первого `\0`).
    pub fn string(&self) -> &[u8] {
        match &self.m_pch_string {
            Some(v) => c_view(v),
            None => b"",
        }
    }

    /// `Get()`: алиас `String()`.
    pub fn get(&self) -> &[u8] {
        self.string()
    }

    /// `Access()`: сырой буфер как есть (может быть NULL → `None`;
    /// включает байты за первым `\0`). Терминатор не входит в срез.
    pub fn access(&self) -> Option<&[u8]> {
        self.m_pch_string.as_deref()
    }

    /// `Access()` (мутирующий доступ к сырому буферу).
    pub fn access_mut(&mut self) -> Option<&mut [u8]> {
        self.m_pch_string.as_deref_mut()
    }

    /// `DetachRawPtr()`: забрать буфер себе, оставив NULL.
    pub fn detach_raw_ptr(&mut self) -> Option<Vec<u8>> {
        self.m_pch_string.take()
    }

    /// `SetPtr(char*)`: принять владение чужим буфером
    /// (`Some(vec![])` ≡ не-NULL указатель на `""`).
    pub fn set_ptr(&mut self, pch_string: Option<Vec<u8>>) {
        self.m_pch_string = pch_string;
    }

    /// `IsEmpty()`: NULL или пустая c-view часть.
    pub fn is_empty(&self) -> bool {
        match &self.m_pch_string {
            None => true,
            Some(v) => c_view(v).is_empty(),
        }
    }

    /// `Length()`: `strlen` c-view части (0 для NULL).
    pub fn length(&self) -> u32 {
        self.string().len() as u32
    }

    /// `Length()` как `usize`.
    pub fn len(&self) -> usize {
        self.string().len()
    }

    /// `SetValue(const char*)`: копия строки; NULL/пустая → NULL.
    /// Вход режется по первому `\0`.
    pub fn set_value(&mut self, pch_string: Option<&[u8]>) {
        let bytes: &[u8] = pch_string.map(c_view).unwrap_or(b"");
        if bytes.is_empty() {
            self.m_pch_string = None;
        } else {
            if bytes.len() + 1 > K_CCH_MAX_STRING_USIZE {
                assert_string_too_long();
            }
            self.m_pch_string = Some(bytes.to_vec());
        }
    }

    /// `SetValue` для `&str`.
    pub fn set_value_str(&mut self, pch_string: Option<&str>) {
        self.set_value(pch_string.map(|s| s.as_bytes()));
    }

    /// `Set(const char*)`: алиас `SetValue`.
    pub fn set(&mut self, pch_string: Option<&[u8]>) {
        self.set_value(pch_string);
    }

    /// `Clear()`: `SetValue(NULL)` → NULL.
    pub fn clear(&mut self) {
        self.set_value(None);
    }

    /// `SetDirect(const char*, size_t)`: ровно `n_chars` байт без поиска
    /// `\0` (внутренние `\0` сохраняются); `n_chars == 0` → NULL.
    /// `None`-вход с ненулевой длиной в C++ — `memcpy` из NULL (UB);
    /// здесь — сброс в NULL. Длина clamp'ится до размера среза.
    pub fn set_direct(&mut self, p_value: Option<&[u8]>, n_chars: usize) {
        self.m_pch_string = None;
        if n_chars > 0 {
            if n_chars + 1 > K_CCH_MAX_STRING_USIZE {
                assert_string_too_long();
            }
            if let Some(v) = p_value {
                let n = n_chars.min(v.len());
                self.m_pch_string = Some(v[..n].to_vec());
            }
        }
    }

    /// `Append(const char*)`: пустое/NULL-добавление — no-op.
    pub fn append(&mut self, pch_addition: Option<&[u8]>) {
        if let Some(a) = pch_addition {
            let cb_len = c_view(a).len();
            if cb_len > 0 {
                self.append_len(Some(a), cb_len);
            }
        }
    }

    /// `Append(const char*, size_t)`: при NULL-себе — фактически `SetDirect`
    /// (невзирая на первый байт); при валидном себе добавляет только если
    /// первый байт добавки не `\0`, копируя `cb_len` байт сырого входа
    /// (поэтому байты за первым `\0` существующей строки отрезаются —
    /// `cbOld` в C++ считается через `strlen`).
    pub fn append_len(&mut self, pch_addition: Option<&[u8]>, cb_len: usize) {
        if self.m_pch_string.is_none() {
            self.set_direct(pch_addition, cb_len);
            return;
        }
        if let Some(a) = pch_addition {
            if !a.is_empty() && a[0] != 0 {
                let n = cb_len.min(a.len());
                let mut new = self.string().to_vec();
                if 1 + new.len() + n > K_CCH_MAX_STRING_USIZE {
                    assert_string_too_long();
                }
                new.extend_from_slice(&a[..n]);
                self.m_pch_string = Some(new);
            }
        }
    }

    /// `AppendChar(char)`: `Append(&ch, 1)`.
    pub fn append_char(&mut self, ch: u8) {
        self.append_len(Some(&[ch]), 1);
    }

    /// `AppendRepeat(char, int)`: при NULL-себе выделяет буфер даже при
    /// нулевом счётчике (валидная пустая строка). Отрицательный счётчик
    /// в C++ — UB; здесь clamp в 0.
    pub fn append_repeat(&mut self, ch: u8, c_count: i32) {
        let count = c_count.max(0) as usize;
        if self.m_pch_string.is_none() {
            if count + 1 > K_CCH_MAX_STRING_USIZE {
                assert_string_too_long();
            }
            self.m_pch_string = Some(vec![ch; count]);
        } else {
            let mut new = self.string().to_vec();
            if 1 + new.len() + count > K_CCH_MAX_STRING_USIZE {
                assert_string_too_long();
            }
            new.resize(new.len() + count, ch);
            self.m_pch_string = Some(new);
        }
    }

    /// `Swap(CUtlString&)`.
    pub fn swap(&mut self, src: &mut CUtlString) {
        std::mem::swap(&mut self.m_pch_string, &mut src.m_pch_string);
    }

    /// `ToLower()`: по c-view части, ASCII `tolower`.
    pub fn to_lower(&mut self) {
        if let Some(v) = self.m_pch_string.as_deref_mut() {
            let end = c_view(v).len();
            for b in &mut v[..end] {
                *b = b.to_ascii_lowercase();
            }
        }
    }

    /// `ToUpper()`: по c-view части, ASCII `toupper`.
    pub fn to_upper(&mut self) {
        if let Some(v) = self.m_pch_string.as_deref_mut() {
            let end = c_view(v).len();
            for b in &mut v[..end] {
                *b = b.to_ascii_uppercase();
            }
        }
    }

    /// `SecureZero()`: занулить c-view часть на месте, не сбрасывая буфер.
    pub fn secure_zero(&mut self) {
        if let Some(v) = self.m_pch_string.as_deref_mut() {
            let end = c_view(v).len();
            for b in &mut v[..end] {
                *b = 0;
            }
        }
    }

    /// `Wipe()`: занулить и освободить (→ NULL).
    pub fn wipe(&mut self) {
        self.secure_zero();
        self.set_value(None);
    }

    /// `Truncate(size_t)`: `m_pchString[nChars] = '\0'` при `nChars < len`,
    /// иначе no-op; NULL — no-op.
    pub fn truncate(&mut self, n_chars: usize) {
        if let Some(v) = self.m_pch_string.as_deref_mut() {
            if c_view(v).len() > n_chars {
                v[n_chars] = 0;
            }
        }
    }

    /// `Replace(char, char)`: все вхождения в c-view части, возвращает счёт.
    pub fn replace_char(&mut self, ch_target: u8, ch_replacement: u8) -> usize {
        let mut c_replacements = 0usize;
        if let Some(v) = self.m_pch_string.as_deref_mut() {
            let end = c_view(v).len();
            for b in &mut v[..end] {
                if *b == ch_target {
                    *b = ch_replacement;
                    c_replacements += 1;
                }
            }
        }
        c_replacements
    }

    /// `Replace(const char*, const char*)`: замена всех непересекающихся
    /// вхождений; `None`-замена ≡ `""` (удаление). `None`/пустая цель —
    /// 0 (в C++ это UB/зацикливание, см. заголовок порта).
    /// Успешная замена всегда оставляет валидный буфер (даже пустой результат).
    pub fn replace(
        &mut self,
        pstr_target: Option<&[u8]>,
        pstr_replacement: Option<&[u8]>,
    ) -> usize {
        self.replace_internal(pstr_target, pstr_replacement, false)
    }

    /// `ReplaceCaseless(const char*, const char*)`: то же, поиск без учёта
    /// ASCII-регистра.
    pub fn replace_caseless(
        &mut self,
        pstr_target: Option<&[u8]>,
        pstr_replacement: Option<&[u8]>,
    ) -> usize {
        self.replace_internal(pstr_target, pstr_replacement, true)
    }

    fn replace_internal(
        &mut self,
        pstr_target: Option<&[u8]>,
        pstr_replacement: Option<&[u8]>,
        caseless: bool,
    ) -> usize {
        let Some(target_raw) = pstr_target else {
            return 0;
        };
        let target: &[u8] = c_view(target_raw);
        if target.is_empty() {
            return 0;
        }
        if self.m_pch_string.is_none() {
            return 0;
        }
        let replacement: &[u8] = pstr_replacement.map(c_view).unwrap_or(b"");
        let hay = self.string().to_vec();

        // Подсчёт хитов непересекающимся проходом (шаг — длина цели).
        let mut hits: Vec<usize> = Vec::new();
        let mut pos = 0usize;
        while pos < hay.len() {
            match find_subslice(&hay[pos..], target, caseless) {
                Some(rel) => {
                    let hit = pos + rel;
                    hits.push(hit);
                    pos = hit + target.len();
                }
                None => break,
            }
        }
        let c_replacements = hits.len();
        if c_replacements == 0 {
            return 0;
        }

        let mut new: Vec<u8> = Vec::new();
        let mut prev = 0usize;
        for &hit in &hits {
            new.extend_from_slice(&hay[prev..hit]);
            new.extend_from_slice(replacement);
            prev = hit + target.len();
        }
        new.extend_from_slice(&hay[prev..]);
        self.m_pch_string = Some(new);
        c_replacements
    }

    /// `IndexOf(const char*)`: индекс первого вхождения или -1.
    /// Пустая цель → 0 (`strstr`); `None`-цель → -1 (в C++ UB).
    pub fn index_of(&self, pstr_target: Option<&[u8]>) -> isize {
        let Some(t) = pstr_target else {
            return -1;
        };
        match find_subslice(self.string(), c_view(t), false) {
            Some(i) => i as isize,
            None => -1,
        }
    }

    /// `BStartsWith(const char*)`: `None`-цель → true.
    pub fn b_starts_with(&self, pch_string: Option<&[u8]>) -> bool {
        match pch_string {
            None => true,
            Some(t) => self.string().starts_with(c_view(t)),
        }
    }

    /// `BStartsWithCaseless(const char*)`.
    pub fn b_starts_with_caseless(&self, pch_string: Option<&[u8]>) -> bool {
        match pch_string {
            None => true,
            Some(t) => {
                let needle = c_view(t);
                let hay = self.string();
                hay.len() >= needle.len() && eq_caseless(&hay[..needle.len()], needle)
            }
        }
    }

    /// `BEndsWith(const char*)`: `None`-/пустая цель → true;
    /// цель длиннее строки → false.
    pub fn b_ends_with(&self, pch_string: Option<&[u8]>) -> bool {
        match pch_string {
            None => true,
            Some(t) => {
                let needle = c_view(t);
                let hay = self.string();
                hay.len() >= needle.len() && &hay[hay.len() - needle.len()..] == needle
            }
        }
    }

    /// `BEndsWithCaseless(const char*)`.
    pub fn b_ends_with_caseless(&self, pch_string: Option<&[u8]>) -> bool {
        match pch_string {
            None => true,
            Some(t) => {
                let needle = c_view(t);
                let hay = self.string();
                hay.len() >= needle.len() && eq_caseless(&hay[hay.len() - needle.len()..], needle)
            }
        }
    }

    /// `RemoveWhitespace()`: вырезать все `isspace`-байты из c-view части,
    /// возвращает число удалённых. NULL → 0.
    pub fn remove_whitespace(&mut self) -> usize {
        if self.m_pch_string.is_none() {
            return 0;
        }
        let old = self.string().to_vec();
        let retained: Vec<u8> = old.iter().copied().filter(|&b| !is_space_byte(b)).collect();
        let removed = old.len() - retained.len();
        self.m_pch_string = Some(retained);
        removed
    }

    /// `TrimWhitespace()`: `V_StrTrim` — пробелы с обоих концов c-view
    /// части; возвращает новую длину. NULL → 0. Валидная строка остаётся
    /// валидной даже при полной обрезке.
    pub fn trim_whitespace(&mut self) -> usize {
        if self.m_pch_string.is_none() {
            return 0;
        }
        let view = self.string().to_vec();
        let mut start = 0usize;
        while start < view.len() && is_space_byte(view[start]) {
            start += 1;
        }
        let mut end = view.len();
        while end > start && is_space_byte(view[end - 1]) {
            end -= 1;
        }
        let new_len = end - start;
        self.m_pch_string = Some(view[start..end].to_vec());
        new_len
    }

    /// `TrimTrailingWhitespace()`: обрезать пробелы с конца (в оригинале —
    /// занулением), возвращает новую длину. NULL/пустая → 0.
    pub fn trim_trailing_whitespace(&mut self) -> usize {
        let Some(v) = self.m_pch_string.as_deref_mut() else {
            return 0;
        };
        let c_len = c_view(v).len();
        if c_len == 0 {
            return 0;
        }
        let mut end = c_len;
        while end > 0 && is_space_byte(v[end - 1]) {
            end -= 1;
        }
        for b in &mut v[end..c_len] {
            *b = 0;
        }
        end
    }

    /// `AppendHex(const uint8*, size_t, bool = true)`: дописать hex-представление.
    /// Пустой вход — no-op; выход за `k_cchMaxString` — no-op (в C++ assert + return).
    pub fn append_hex(&mut self, pb_input: &[u8], lowercase: bool) {
        if pb_input.is_empty() {
            return;
        }
        let existing_len = self.length() as usize;
        if existing_len >= K_CCH_MAX_STRING_USIZE
            || pb_input.len() * 2 >= K_CCH_MAX_STRING_USIZE - existing_len
        {
            return;
        }
        let lookup: &[u8] = if lowercase {
            b"0123456789abcdef"
        } else {
            b"0123456789ABCDEF"
        };
        let mut new = self.string().to_vec();
        for &val in pb_input {
            new.push(lookup[(val >> 4) as usize]);
            new.push(lookup[(val & 15) as usize]);
        }
        self.m_pch_string = Some(new);
    }

    /// `FormatV` + `Format`: отформатировать и заменить содержимое.
    /// Возвращает длину результата (как `vasprintf`). Пустой результат
    /// через `SetValue` даёт NULL.
    pub fn format_with(&mut self, args: fmt::Arguments<'_>) -> usize {
        let formatted = args.to_string();
        let len = formatted.len();
        self.set_value(Some(formatted.as_bytes()));
        len
    }

    /// `VAppendFormat` + `AppendFormat`: отформатировать и дописать.
    /// Возвращает длину отформатированного куска.
    pub fn append_format_with(&mut self, args: fmt::Arguments<'_>) -> usize {
        let formatted = args.to_string();
        let len = formatted.len();
        self.append_len(Some(formatted.as_bytes()), len);
        len
    }

    /// `TruncateUTF8Bytes(size_t)`.
    pub fn truncate_utf8_bytes(&mut self, un_max_bytes: usize) -> bool {
        self.truncate_utf8_internal(usize::MAX, un_max_bytes)
    }

    /// `TruncateUTF8Chars(size_t)`.
    pub fn truncate_utf8_chars(&mut self, un_max_chars: usize) -> bool {
        self.truncate_utf8_internal(un_max_chars, usize::MAX)
    }

    /// `TruncateUTF8Internal` (в C++ private).
    ///
    /// Проверка continuation-байт: вызывающий код передаёт
    /// `BVerifyValidUTF8Continuation(unBytes, n, pbCharacters + 1)`, а та
    /// читает `pbCharacters[i + unStart]` от переданной базы — суммарно
    /// `orig[unBytes + 1 + i]`, то есть настоящие continuation-байты
    /// (воспроизведено как есть, со сдвигом базы).
    /// Чтение за концом буфера в C++ (обрезанная последовательность в конце
    /// строки) — UB; здесь отсутствующий байт читается как 0, и проверка
    /// предсказуемо проваливается.
    /// Кап применяется только к началу символа: символ, начавшийся до капа,
    /// может вывести длину за `unMaxBytes`.
    pub fn truncate_utf8_internal(&mut self, un_max_chars: usize, un_max_bytes: usize) -> bool {
        let Some(buf) = self.m_pch_string.clone() else {
            return false;
        };
        let get = |i: usize| -> u8 { buf.get(i).copied().unwrap_or(0) };
        // Как в C++: база сдвинута на 1 в вызове, внутри индекс от базы —
        // суммарно orig[un_bytes + 1 + i].
        let verify_continuation = |un_bytes: usize, continuation_len: usize| -> bool {
            (0..continuation_len).all(|i| (get(1 + un_bytes + i) & 0xC0) == 0x80)
        };

        let mut un_bytes = 0usize;
        let mut un_chars = 0usize;
        let mut success = true;
        while un_bytes < un_max_bytes && un_chars < un_max_chars && get(un_bytes) != 0 {
            let lead = get(un_bytes);
            let (lead_ok, advance) = if lead & 0x80 == 0 {
                (true, 1)
            } else if lead & 0xE0 == 0xC0 {
                (verify_continuation(un_bytes, 1), 2)
            } else if lead & 0xF0 == 0xE0 {
                (verify_continuation(un_bytes, 2), 3)
            } else if lead & 0xF8 == 0xF0 {
                (verify_continuation(un_bytes, 3), 4)
            } else if lead & 0xFC == 0xF8 {
                (verify_continuation(un_bytes, 4), 5)
            } else if lead & 0xFE == 0xFC {
                (verify_continuation(un_bytes, 5), 6)
            } else {
                (false, 0)
            };
            if !lead_ok {
                success = false;
                break;
            }
            un_bytes += advance;
            un_chars += 1;
        }

        if let Some(v) = self.m_pch_string.as_deref_mut() {
            if un_bytes < v.len() {
                v[un_bytes] = 0;
            }
        }
        success
    }

    /// `HashString(String())` (специализация `HashFunctor<CUtlString>`).
    pub fn hash_string(&self) -> u32 {
        murmur_hash3_32(self.string(), 1047, false)
    }

    /// `HashStringCaseless(String())` (`HashFunctorUtlStringCaseless`).
    pub fn hash_string_caseless(&self) -> u32 {
        murmur_hash3_32(self.string(), 1047, true)
    }
}

impl Clone for CUtlString {
    /// Копирующий конструктор C++ (`SetValue(src.String())`): валидная
    /// пустая строка клонируется в NULL.
    fn clone(&self) -> Self {
        CUtlString::from_utl_string(self)
    }
}

impl From<&str> for CUtlString {
    fn from(s: &str) -> Self {
        CUtlString::from_cstr_str(Some(s))
    }
}

impl From<Option<&str>> for CUtlString {
    fn from(s: Option<&str>) -> Self {
        CUtlString::from_cstr_str(s)
    }
}

impl From<String> for CUtlString {
    fn from(s: String) -> Self {
        CUtlString::from_cstr(Some(s.as_bytes()))
    }
}

impl From<&CUtlString> for CUtlString {
    fn from(s: &CUtlString) -> Self {
        CUtlString::from_utl_string(s)
    }
}

impl fmt::Display for CUtlString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.string()))
    }
}

/// `operator=` из `const char*`: `SetValue`.
impl From<&[u8]> for CUtlString {
    fn from(s: &[u8]) -> Self {
        CUtlString::from_cstr(Some(s))
    }
}

// Сравнения — через `String()` (strcmp по c-view), как в C++: NULL из
// `String()` превращается в "", поэтому `None == "" == валидная пустая`.
impl PartialEq for CUtlString {
    fn eq(&self, other: &Self) -> bool {
        self.string() == other.string()
    }
}
impl Eq for CUtlString {}

impl PartialOrd for CUtlString {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CUtlString {
    fn cmp(&self, other: &Self) -> Ordering {
        self.string().cmp(other.string())
    }
}

impl PartialEq<&str> for CUtlString {
    fn eq(&self, other: &&str) -> bool {
        self.string() == c_view(other.as_bytes())
    }
}

impl PartialEq<Option<&str>> for CUtlString {
    fn eq(&self, other: &Option<&str>) -> bool {
        let rhs: &[u8] = other.map(|s| c_view(s.as_bytes())).unwrap_or(b"");
        self.string() == rhs
    }
}

impl PartialEq<CUtlString> for &str {
    fn eq(&self, other: &CUtlString) -> bool {
        other == self
    }
}

impl PartialOrd<&str> for CUtlString {
    fn partial_cmp(&self, other: &&str) -> Option<Ordering> {
        Some(self.string().cmp(c_view(other.as_bytes())))
    }
}

impl PartialOrd<CUtlString> for &str {
    fn partial_cmp(&self, other: &CUtlString) -> Option<Ordering> {
        other.partial_cmp(self).map(Ordering::reverse)
    }
}

/// `operator+=` (`const char*`): `Append`.
impl AddAssign<&str> for CUtlString {
    fn add_assign(&mut self, rhs: &str) {
        self.append(Some(rhs.as_bytes()));
    }
}

impl AddAssign<Option<&[u8]>> for CUtlString {
    fn add_assign(&mut self, rhs: Option<&[u8]>) {
        self.append(rhs);
    }
}

impl AddAssign<&CUtlString> for CUtlString {
    fn add_assign(&mut self, rhs: &CUtlString) {
        let addition = rhs.string().to_vec();
        self.append(Some(&addition));
    }
}

/// std-`Hash` согласован с `Eq` (хэшируется c-view из `String()`).
impl Hash for CUtlString {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.string().hash(state);
        state.write_u8(0);
    }
}

//-----------------------------------------------------------------------------
// `CDefCaselessUtlStringEquals` / `CDefCaselessUtlStringLess` (utlstring.h:636-657)
//-----------------------------------------------------------------------------

/// `CDefCaselessUtlStringEquals`: caseless-равенство двух `CUtlString`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefCaselessUtlStringEquals;

impl CDefCaselessUtlStringEquals {
    pub fn new() -> Self {
        CDefCaselessUtlStringEquals
    }

    /// `CDefCaselessUtlStringEquals(int)` — аргумент игнорируется.
    pub fn with_int(_i: i32) -> Self {
        CDefCaselessUtlStringEquals
    }

    /// `operator()(lhs, rhs)`: `V_stricmp(lhs, rhs) == 0`.
    pub fn call(&self, lhs: &CUtlString, rhs: &CUtlString) -> bool {
        cmp_caseless(lhs.string(), rhs.string()) == Ordering::Equal
    }

    /// `operator!()`: всегда false.
    pub fn operator_not(&self) -> bool {
        false
    }
}

/// `CDefCaselessUtlStringLess`: caseless-порядок двух `CUtlString`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefCaselessUtlStringLess;

impl CDefCaselessUtlStringLess {
    pub fn new() -> Self {
        CDefCaselessUtlStringLess
    }

    /// `CDefCaselessUtlStringLess(int)` — аргумент игнорируется.
    pub fn with_int(_i: i32) -> Self {
        CDefCaselessUtlStringLess
    }

    /// `operator()(lhs, rhs)`: `V_stricmp(lhs, rhs) < 0`.
    pub fn call(&self, lhs: &CUtlString, rhs: &CUtlString) -> bool {
        cmp_caseless(lhs.string(), rhs.string()) == Ordering::Less
    }

    /// `operator!()`: всегда false.
    pub fn operator_not(&self) -> bool {
        false
    }
}

//-----------------------------------------------------------------------------
// Hash functor'ы (utlstring.h:659-683)
//-----------------------------------------------------------------------------

/// Специализация `HashFunctor<CUtlString>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorCUtlString;

impl HashFunctorCUtlString {
    pub fn new() -> Self {
        HashFunctorCUtlString
    }

    /// `operator()(strKey)`: `HashString(strKey.String())`.
    pub fn call(&self, str_key: &CUtlString) -> u32 {
        str_key.hash_string()
    }
}

/// `HashFunctorUtlStringCaseless`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorUtlStringCaseless;

impl HashFunctorUtlStringCaseless {
    pub fn new() -> Self {
        HashFunctorUtlStringCaseless
    }

    /// `operator()(strKey)`: `HashStringCaseless(strKey.String())`.
    pub fn call(&self, str_key: &CUtlString) -> u32 {
        str_key.hash_string_caseless()
    }
}

/// `HashItem(const CUtlString&)`: `HashString(item)`.
pub fn hash_item(item: &CUtlString) -> u32 {
    item.hash_string()
}

/// `Format(...)`-аналог: `target.format_with(format_args!(...))`.
#[macro_export]
macro_rules! utl_format {
    ($target:expr, $($arg:tt)*) => {
        $target.format_with(format_args!($($arg)*))
    };
}

/// `AppendFormat(...)`-аналог: `target.append_format_with(format_args!(...))`.
#[macro_export]
macro_rules! utl_append_format {
    ($target:expr, $($arg:tt)*) => {
        $target.append_format_with(format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> CUtlString {
        CUtlString::from_cstr_str(Some(text))
    }

    #[test]
    fn default_is_null() {
        let v = CUtlString::new();
        assert!(!v.is_valid());
        assert!(v.is_empty());
        assert_eq!(v.string(), b"");
        assert_eq!(v.length(), 0);
        assert_eq!(v.len(), 0);
        assert_eq!(v.access(), None);
        let d = CUtlString::default();
        assert!(!d.is_valid());
    }

    #[test]
    fn set_value_null_and_empty_are_invalid() {
        let mut v = s("abc");
        assert!(v.is_valid());
        v.set_value(None);
        assert!(!v.is_valid());
        assert_eq!(v.string(), b"");

        v.set(Some(b"abc".as_slice()));
        v.set_value_str(Some(""));
        assert!(!v.is_valid());

        // Начинается с \0 — тоже NULL (проверяется *pchString).
        v.set_value(Some(b"\0abc".as_slice()));
        assert!(!v.is_valid());
    }

    #[test]
    fn set_value_truncates_at_interior_nul() {
        let v = CUtlString::from_cstr(Some(b"a\0b".as_slice()));
        assert!(v.is_valid());
        assert_eq!(v.string(), b"a");
        assert_eq!(v.length(), 1);
    }

    #[test]
    fn preallocated_is_valid_empty() {
        let v = CUtlString::with_preallocated(8);
        assert!(v.is_valid());
        assert!(v.is_empty());
        assert_eq!(v.string(), b"");
        assert_eq!(v.access().map(|a| a.len()), Some(7));

        let z = CUtlString::with_preallocated(0);
        assert!(!z.is_valid());
    }

    #[test]
    fn clone_of_valid_empty_becomes_invalid() {
        // Копирующий конструктор C++: SetValue(src.String()) с "" -> NULL.
        let v = CUtlString::with_preallocated(4);
        let c = v.clone();
        assert!(!c.is_valid());
        assert_eq!(c.string(), b"");

        let w = s("hello");
        let c2 = w.clone();
        assert!(c2.is_valid());
        assert_eq!(c2.string(), b"hello");
    }

    #[test]
    fn append_to_null_and_empty_noop() {
        let mut v = CUtlString::new();
        v.append(None);
        assert!(!v.is_valid());
        v.append(Some(b"".as_slice()));
        assert!(!v.is_valid());
        v.append(Some(b"ab".as_slice()));
        assert!(v.is_valid());
        assert_eq!(v.string(), b"ab");
        v.append(Some(b"".as_slice()));
        v.append(None);
        assert_eq!(v.string(), b"ab");
        v.append(Some(b"cd".as_slice()));
        assert_eq!(v.string(), b"abcd");
    }

    #[test]
    fn append_len_null_branch_set_direct() {
        // NULL-себе: SetDirect невзирая на первый байт.
        let mut v = CUtlString::new();
        v.append_len(Some(b"\0x".as_slice()), 2);
        assert!(v.is_valid());
        assert_eq!(v.string(), b"");
        assert_eq!(v.length(), 0);

        // Существующая строка: добавление, начинающееся с \0, — no-op.
        let mut w = s("ab");
        w.append_len(Some(b"\0x".as_slice()), 2);
        assert_eq!(w.string(), b"ab");

        // append_len с cb_len, включающим байты за внутренним \0 входа.
        w.append_len(Some(b"c\0d".as_slice()), 3);
        assert_eq!(w.string(), b"abc");
    }

    #[test]
    fn append_drops_bytes_after_interior_nul_of_self() {
        // cbOld считается через strlen: хвост за внутренним \0 теряется.
        let mut v = CUtlString::new();
        v.set_direct(Some(b"a\0b".as_slice()), 3);
        assert_eq!(v.string(), b"a");
        v.append(Some(b"c".as_slice()));
        assert_eq!(v.string(), b"ac");
        assert_eq!(v.access(), Some(b"ac".as_slice()));
    }

    #[test]
    fn append_char_zero_nuances() {
        let mut v = CUtlString::new();
        v.append_char(0);
        assert!(v.is_valid());
        assert_eq!(v.string(), b"");
        v.append_char(b'x');
        assert_eq!(v.string(), b"x");
        // На валидной строке \0-добавление — no-op (проверка pchAddition[0]).
        v.append_char(0);
        assert_eq!(v.string(), b"x");
    }

    #[test]
    fn append_repeat_cases() {
        let mut v = CUtlString::new();
        v.append_repeat(b'a', 0);
        assert!(v.is_valid());
        assert_eq!(v.string(), b"");
        v.append_repeat(b'b', 3);
        assert_eq!(v.string(), b"bbb");
        v.append_repeat(b'c', -5);
        assert_eq!(v.string(), b"bbb");
        v.append_repeat(b'd', 1);
        assert_eq!(v.string(), b"bbbd");
    }

    #[test]
    fn comparisons_use_string_view() {
        // NULL == валидная пустая == "" (String()).
        assert_eq!(CUtlString::new(), s(""));
        assert_eq!(CUtlString::with_preallocated(4), CUtlString::new());
        assert_eq!(s("abc"), "abc");
        assert_ne!(s("abc"), "abd");
        assert_eq!(CUtlString::new(), None);
        assert_eq!(s("abc"), Some("abc"));
        assert!(s("abc") < s("abd"));
        assert!(s("b") > s("a"));
        assert!(s("abc") < "abd");
        assert!("abc" < s("abd"));
        assert_eq!(s("abc").cmp(&s("abc")), Ordering::Equal);
    }

    #[test]
    fn add_assign_and_traits() {
        let mut v = s("ab");
        v += "cd";
        assert_eq!(v.string(), b"abcd");
        v += Some(b"e".as_slice());
        assert_eq!(v.string(), b"abcde");
        let w = s("f");
        v += &w;
        assert_eq!(v.string(), b"abcdef");
        assert_eq!(v.to_string(), "abcdef");
    }

    #[test]
    fn swap_and_detach_and_set_ptr() {
        let mut a = s("one");
        let mut b = CUtlString::new();
        a.swap(&mut b);
        assert!(!a.is_valid());
        assert_eq!(b.string(), b"one");

        let raw = b.detach_raw_ptr();
        assert_eq!(raw, Some(b"one".to_vec()));
        assert!(!b.is_valid());

        b.set_ptr(Some(b"two".to_vec()));
        assert_eq!(b.string(), b"two");
        b.set_ptr(Some(Vec::new()));
        assert!(b.is_valid());
        assert!(b.is_empty());
        b.set_ptr(None);
        assert!(!b.is_valid());
    }

    #[test]
    fn case_convert_and_truncate() {
        let mut v = CUtlString::from_cstr(Some(b"AbC\xc3\xa9z".as_slice()));
        v.to_lower();
        assert_eq!(v.string(), b"abc\xc3\xa9z");
        v.to_upper();
        assert_eq!(v.string(), b"ABC\xc3\xa9Z");
        v.truncate(2);
        assert_eq!(v.string(), b"AB");
        v.truncate(10);
        assert_eq!(v.string(), b"AB");

        let mut n = CUtlString::new();
        n.to_lower();
        n.truncate(0);
        assert!(!n.is_valid());
    }

    #[test]
    fn secure_zero_and_wipe() {
        let mut v = s("secret");
        v.secure_zero();
        assert!(v.is_valid());
        assert_eq!(v.string(), b"");
        assert_eq!(v.access(), Some(vec![0u8; 6].as_slice()));

        let mut w = s("secret");
        w.wipe();
        assert!(!w.is_valid());
        assert_eq!(w.access(), None);
    }

    #[test]
    fn replace_char_cases() {
        let mut v = s("aabaa");
        assert_eq!(v.replace_char(b'a', b'x'), 4);
        assert_eq!(v.string(), b"xxbxx");
        assert_eq!(v.replace_char(b'q', b'y'), 0);
        let mut n = CUtlString::new();
        assert_eq!(n.replace_char(b'a', b'b'), 0);
    }

    #[test]
    fn replace_string_cases() {
        let mut v = s("foo bar foo");
        assert_eq!(
            v.replace(Some(b"foo".as_slice()), Some(b"baz".as_slice())),
            2
        );
        assert_eq!(v.string(), b"baz bar baz");

        // Удаление None-заменой.
        let mut w = s("a-b-c-");
        assert_eq!(w.replace(Some(b"-".as_slice()), None), 3);
        assert_eq!(w.string(), b"abc");

        // Непересекающиеся вхождения: "aaa" / "aa" -> "ba", 1 замена.
        let mut u = s("aaa");
        assert_eq!(u.replace(Some(b"aa".as_slice()), Some(b"b".as_slice())), 1);
        assert_eq!(u.string(), b"ba");

        // Пустая/NULL цель — 0 и без изменений (UB/цикл в C++).
        let mut t = s("abc");
        assert_eq!(t.replace(Some(b"".as_slice()), Some(b"x".as_slice())), 0);
        assert_eq!(t.replace(None, Some(b"x".as_slice())), 0);
        assert_eq!(t.string(), b"abc");
    }

    #[test]
    fn replace_whole_string_gives_valid_empty() {
        // nNewLength == 1 shortcut в C++: валидный пустой буфер.
        let mut v = s("foo");
        assert_eq!(v.replace(Some(b"foo".as_slice()), Some(b"".as_slice())), 1);
        assert!(v.is_valid());
        assert!(v.is_empty());
    }

    #[test]
    fn replace_caseless_cases() {
        let mut v = s("Foo FOO foo");
        assert_eq!(
            v.replace_caseless(Some(b"foo".as_slice()), Some(b"bar".as_slice())),
            3
        );
        assert_eq!(v.string(), b"bar bar bar");
    }

    #[test]
    fn index_of_starts_ends() {
        let v = s("hello world");
        assert_eq!(v.index_of(Some(b"world".as_slice())), 6);
        assert_eq!(v.index_of(Some(b"o".as_slice())), 4);
        assert_eq!(v.index_of(Some(b"zzz".as_slice())), -1);
        assert_eq!(v.index_of(Some(b"".as_slice())), 0);
        assert_eq!(v.index_of(None), -1);

        assert!(v.b_starts_with(Some(b"hello".as_slice())));
        assert!(!v.b_starts_with(Some(b"Hello".as_slice())));
        assert!(v.b_starts_with_caseless(Some(b"HELLO".as_slice())));
        assert!(v.b_starts_with(None));
        assert!(v.b_starts_with(Some(b"".as_slice())));

        assert!(v.b_ends_with(Some(b"world".as_slice())));
        assert!(!v.b_ends_with(Some(b"WORLD".as_slice())));
        assert!(v.b_ends_with_caseless(Some(b"WORLD".as_slice())));
        assert!(v.b_ends_with(None));
        assert!(v.b_ends_with(Some(b"".as_slice())));
        assert!(!v.b_ends_with(Some(b"hello world!".as_slice())));
    }

    #[test]
    fn remove_and_trim_whitespace() {
        let mut v = s(" a b\tc ");
        assert_eq!(v.remove_whitespace(), 4);
        assert_eq!(v.string(), b"abc");

        let mut w = s("  hello world  ");
        assert_eq!(w.trim_whitespace(), 11);
        assert_eq!(w.string(), b"hello world");

        // Всё пробелы: длина 0, валидность сохранена (буфер на месте).
        let mut u = s("   ");
        assert_eq!(u.trim_whitespace(), 0);
        assert!(u.is_valid());
        assert_eq!(u.string(), b"");

        let mut t = s("abc   ");
        assert_eq!(t.trim_trailing_whitespace(), 3);
        assert_eq!(t.string(), b"abc");
        let mut all = s("   ");
        assert_eq!(all.trim_trailing_whitespace(), 0);
        assert_eq!(all.string(), b"");

        let mut n = CUtlString::new();
        assert_eq!(n.remove_whitespace(), 0);
        assert_eq!(n.trim_whitespace(), 0);
        assert_eq!(n.trim_trailing_whitespace(), 0);
        assert!(!n.is_valid());
    }

    #[test]
    fn append_hex_cases() {
        let mut v = s("id:");
        v.append_hex(&[0xDE, 0xAD, 0x00, 0xFF], true);
        assert_eq!(v.string(), b"id:dead00ff");
        v.append_hex(&[0xAB], false);
        assert_eq!(v.string(), b"id:dead00ffAB");
        v.append_hex(&[], true);
        assert_eq!(v.string(), b"id:dead00ffAB");

        let mut n = CUtlString::new();
        n.append_hex(&[0x01], true);
        assert!(n.is_valid());
        assert_eq!(n.string(), b"01");
    }

    #[test]
    fn format_with_and_append_format() {
        let mut v = s("old");
        let len = v.format_with(format_args!("n={} s={}", 42, "x"));
        assert_eq!(len, 8);
        assert_eq!(v.string(), b"n=42 s=x");

        let len = v.append_format_with(format_args!("+{}", 7));
        assert_eq!(len, 2);
        assert_eq!(v.string(), b"n=42 s=x+7");

        // Пустой результат Format -> SetValue("") -> NULL.
        let len = v.format_with(format_args!(""));
        assert_eq!(len, 0);
        assert!(!v.is_valid());

        let mut m = CUtlString::new();
        let len = utl_append_format!(m, "[{}]", 1);
        assert_eq!(len, 3);
        assert_eq!(m.string(), b"[1]");
        let len = utl_format!(m, "v{}", 2);
        assert_eq!(len, 2);
        assert_eq!(m.string(), b"v2");
    }

    #[test]
    fn truncate_utf8_ascii() {
        let mut v = s("abcdef");
        assert!(v.truncate_utf8_bytes(3));
        assert_eq!(v.string(), b"abc");

        let mut w = s("abcdef");
        assert!(w.truncate_utf8_chars(2));
        assert_eq!(w.string(), b"ab");

        let mut n = CUtlString::new();
        assert!(!n.truncate_utf8_bytes(5));
        assert!(!n.truncate_utf8_chars(5));
    }

    #[test]
    fn truncate_utf8_multibyte_and_overshoot() {
        // Валидный 2-байтовый символ в позиции 0 проходит проверку.
        let mut v = CUtlString::from_cstr(Some(b"\xc3\xa9".as_slice()));
        assert!(v.truncate_utf8_bytes(usize::MAX));
        assert_eq!(v.string(), b"\xc3\xa9");

        // Кап по байтам применяется только к началу символа: при капе 1
        // символ включён целиком — длина 2 > капа.
        let mut w = CUtlString::from_cstr(Some(b"\xc3\xa9".as_slice()));
        assert!(w.truncate_utf8_bytes(1));
        assert_eq!(w.string(), b"\xc3\xa9");

        // Кап 2 на "aé": второй символ начинается при unBytes=1 < 2 и
        // включается целиком — длина 3 > капа.
        let mut u = CUtlString::from_cstr(Some(b"a\xc3\xa9".as_slice()));
        assert!(u.truncate_utf8_bytes(2));
        assert_eq!(u.string(), b"a\xc3\xa9");

        // Обрезанная последовательность в конце: continuation-байта нет
        // (в C++ это чтение терминатора/за концом буфера) -> false, обрезка.
        let mut t = CUtlString::from_cstr(Some(b"a\xc3".as_slice()));
        assert!(!t.truncate_utf8_bytes(usize::MAX));
        assert_eq!(t.string(), b"a");
    }

    #[test]
    fn truncate_utf8_reproduces_original_off_by_one() {
        // Регрессия центрального FAIL: ожидался false для валидного "é",
        // но в C++ это true. Разбор сдвига базы: TruncateUTF8Internal
        // зовёт BVerifyValidUTF8Continuation(unBytes, n, pbCharacters + 1),
        // а та читает pbCharacters[i + unStart] от переданной базы —
        // суммарно orig[1 + unBytes + i], т.е. ровно continuation-байты
        // символа. Сдвига на байт в эффекте нет (проверено дословной
        // C++-выжимкой utlstring.cpp:448-545: "é" -> ok=1, без изменений).
        let mut v = CUtlString::from_cstr(Some(b"\xc3\xa9".as_slice()));
        assert!(v.truncate_utf8_bytes(usize::MAX));
        assert_eq!(v.string(), b"\xc3\xa9");

        // 3-байтный символ + следующий ASCII: impl со сдвигом на байт
        // читал бы orig[p+2], orig[p+3] = AC, 'x' и падал бы здесь.
        let mut w = CUtlString::from_cstr(Some(b"\xe2\x82\xacx".as_slice()));
        assert!(w.truncate_utf8_bytes(usize::MAX));
        assert_eq!(w.string(), b"\xe2\x82\xacx");

        // 4-байтный символ + '!'.
        let mut u = CUtlString::from_cstr(Some(b"\xf0\x9f\x98\x80!".as_slice()));
        assert!(u.truncate_utf8_bytes(usize::MAX));
        assert_eq!(u.string(), b"\xf0\x9f\x98\x80!");

        // А вот второй continuation битый (0x28 на месте orig[p+2]):
        // false и обрезка перед символом — как в C++.
        let mut t = CUtlString::from_cstr(Some(b"a\xe0\xa0\x28".as_slice()));
        assert!(!t.truncate_utf8_bytes(usize::MAX));
        assert_eq!(t.string(), b"a");
    }

    #[test]
    fn truncate_utf8_invalid_sequences() {
        // Битый continuation в позиции 1: "a C3 28" — проверка читает
        // байт C3+1 = 0x28, не continuation -> false, обрезка перед символом.
        let mut v = CUtlString::from_cstr(Some(b"a\xc3\x28".as_slice()));
        assert!(!v.truncate_utf8_bytes(usize::MAX));
        assert_eq!(v.string(), b"a");

        // Голый continuation-байт как lead (0x80..0xBF не попадает ни в
        // один паттерн) -> false на месте.
        let mut w = CUtlString::from_cstr(Some(b"a\x80".as_slice()));
        assert!(!w.truncate_utf8_bytes(usize::MAX));
        assert_eq!(w.string(), b"a");
    }

    #[test]
    fn caseless_functors() {
        let eq = CDefCaselessUtlStringEquals::new();
        let eq2 = CDefCaselessUtlStringEquals::with_int(5);
        assert!(!eq.operator_not());
        assert!(eq.call(&s("AbC"), &s("aBc")));
        assert!(eq2.call(&s("x"), &s("X")));
        assert!(!eq.call(&s("abc"), &s("abd")));

        let less = CDefCaselessUtlStringLess::with_int(0);
        assert!(!less.operator_not());
        assert!(less.call(&s("abc"), &s("ABD")));
        assert!(!less.call(&s("ABD"), &s("abc")));
        assert!(!less.call(&s("abc"), &s("ABC")));
    }

    #[test]
    fn hashing() {
        // MurmurHash3 x86_32 seed 1047: значения сверены с независимой
        // реализацией канонического алгоритма (пустая строка и "hello").
        // Старое ожидание для "" (0x7a2b_9c47) было неверно: для пустой
        // строки хэш = fmix32(seed) = fmix32(1047) = 0x15c7_1410, что
        // следует и из констант/шагов в generichash.h (HashInt64).
        assert_eq!(murmur_hash3_32(b"", 1047, false), 0x15c7_1410);
        assert_eq!(murmur_hash3_32(b"hello", 1047, false), 0xd200_33c8);
        assert_eq!(s("hello").hash_string(), 0xd200_33c8);
        // Границы body/tail: длины 1..3 — только tail, 4 — один блок без
        // хвоста, 5 и 11 — блок(и) + хвост. Значения — независимая
        // питон-реализация канонического MurmurHash3_x86_32, seed 1047.
        assert_eq!(murmur_hash3_32(b"a", 1047, false), 0x6d85_b067);
        assert_eq!(murmur_hash3_32(b"ab", 1047, false), 0x82a8_a35c);
        assert_eq!(murmur_hash3_32(b"abc", 1047, false), 0xe091_3baa);
        assert_eq!(murmur_hash3_32(b"abcd", 1047, false), 0xa276_1894);
        assert_eq!(murmur_hash3_32(b"abcde", 1047, false), 0x2e8b_5936);
        assert_eq!(murmur_hash3_32(b"hello world", 1047, false), 0xf123_b6e3);
        // Caseless: регистр не влияет (байты в ASCII-lowercase), но
        // чувствительный хэш "Hello" отличается от "hello".
        assert_eq!(murmur_hash3_32(b"Hello", 1047, false), 0xf0a1_e3c5);
        assert_eq!(murmur_hash3_32(b"Hello", 1047, true), 0xd200_33c8);
        assert_eq!(murmur_hash3_32(b"HeLLo", 1047, true), 0xd200_33c8);
    }

    #[test]
    fn hash_properties() {
        assert_eq!(s("hello").hash_string(), s("hello").hash_string());
        assert_eq!(hash_item(&s("hello")), s("hello").hash_string());
        let f = HashFunctorCUtlString::new();
        assert_eq!(f.call(&s("hello")), s("hello").hash_string());
        let fc = HashFunctorUtlStringCaseless::new();
        assert_eq!(fc.call(&s("HeLLo")), s("hello").hash_string_caseless());
        assert_eq!(
            s("HeLLo").hash_string_caseless(),
            s("hello").hash_string_caseless()
        );
        // NULL и "" хэшируются одинаково (через String()).
        assert_eq!(
            CUtlString::new().hash_string(),
            CUtlString::with_preallocated(2).hash_string()
        );
    }

    #[test]
    fn clear_and_from_conversions() {
        let mut v = s("abc");
        v.clear();
        assert!(!v.is_valid());

        let a: CUtlString = "xyz".into();
        assert_eq!(a.string(), b"xyz");
        let b: CUtlString = Option::<&str>::None.into();
        assert!(!b.is_valid());
        let c: CUtlString = String::from("q").into();
        assert_eq!(c.string(), b"q");
        let d = CUtlString::from(&a);
        assert_eq!(d.string(), b"xyz");
    }
}
