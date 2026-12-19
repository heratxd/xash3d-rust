//! Порт `mainui/miniutl/generichash.h` (Valve, 186 строк) в Rust.
//!
//! Standalone: package `w3_b208`, edition 2021, ноль зависимостей.
//! Собственная логика заголовка перенесена дословно; реализации
//! `MurmurHash3_32`/`MurmurHash3_128` в самом заголовке только объявлены
//! (строки 29-30), поэтому здесь они написаны по каноническому
//! public-domain алгоритму Austin Appleby (MurmurHash3 x86_32 / x86_128)
//! с valve'овским caseless-вариантом: маска `0xDFDFDFDF` на каждый
//! 32-битный блок и на собранный хвост (сброс бита 5 в каждом байте =
//! приведение a-z к A-Z), формула маски из tier1/murmurhash3.cpp:
//! `0xDFDFDFDF | ((uint32)bCaselessStringVariant - 1)` — при `false`
//! даёт `0xFFFFFFFF` (без маски), при `true` — `0xDFDFDFDF`.

use std::ffi::{c_char, CStr};
use std::marker::PhantomData;

// --- dedup-типы зависимостей (miniutl.h) ---

/// dedup: `miniutl.h:175` `typedef uint32_t uint32`.
#[allow(non_camel_case_types)]
pub type uint32 = u32;
/// dedup: `miniutl.h:178` `typedef uint64_t uint64`.
#[allow(non_camel_case_types)]
pub type uint64 = u64;
/// dedup: `miniutl.h:169` `typedef uint8_t uint8`.
#[allow(non_camel_case_types)]
pub type uint8 = u8;

/// Сид строковых хэшей из generichash.h: `1047 /*anything will do for a seed*/`.
pub const HASH_STRING_SEED: u32 = 1047;

// --- MurmurHash3_32 (объявление: generichash.h:29) ---

/// Длина ключа в C-сигнатуре — отдельный аргумент; в Rust это срез,
/// но len-вариант сохранён для дословного соответствия.
pub fn murmur_hash3_32_len(key: &[u8], len: usize, seed: u32, caseless: bool) -> u32 {
    assert!(
        len <= key.len(),
        "MurmurHash3_32: len больше среза (в C это чтение за пределами буфера)"
    );
    let data = &key[..len];
    let nblocks = len / 4;
    // Valve: 0xDFDFDFDF | ((uint32)bCaselessStringVariant - 1).
    let mask: u32 = 0xDF_DF_DF_DF | (caseless as u32).wrapping_sub(1);
    let mut h1: u32 = seed;

    // body: блоки по 4 байта, little-endian (`LittleDWord` в C).
    for i in 0..nblocks {
        let mut k1 = u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        k1 &= mask;
        k1 = k1.wrapping_mul(0xcc9e_2d51);
        k1 = k1.rotate_left(15); // (k1 << 15) | (k1 >> 17)
        k1 = k1.wrapping_mul(0x1b87_3593);
        h1 ^= k1;
        h1 = h1.rotate_left(13); // (h1 << 13) | (h1 >> 19)
        h1 = h1.wrapping_mul(5).wrapping_add(0xe654_6b64);
    }

    // tail: fallthrough switch(len & 3) в C.
    let tail = &data[nblocks * 4..];
    if !tail.is_empty() {
        let mut k1: u32 = 0;
        if tail.len() >= 3 {
            k1 ^= (tail[2] as u32) << 16;
        }
        if tail.len() >= 2 {
            k1 ^= (tail[1] as u32) << 8;
        }
        k1 ^= tail[0] as u32;
        k1 &= mask;
        k1 = k1.wrapping_mul(0xcc9e_2d51);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(0x1b87_3593);
        h1 ^= k1;
    }

    // finalization
    h1 ^= len as u32;
    fmix32(h1)
}

/// `MurmurHash3_32(key, len, seed, bCaselessStringVariant = false)`.
pub fn murmur_hash3_32(key: &[u8], seed: u32, caseless: bool) -> u32 {
    murmur_hash3_32_len(key, key.len(), seed, caseless)
}

/// C-имя и C-сигнатура (generichash.h:29): ключ + явная длина.
#[allow(non_snake_case)]
pub fn MurmurHash3_32(key: &[u8], len: usize, seed: u32, caseless: bool) -> u32 {
    murmur_hash3_32_len(key, len, seed, caseless)
}

/// Финализация MurmurHash3 (`fmix32`) — в точности тело `HashInt`.
pub fn fmix32(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h
}

// --- MurmurHash3_128 (объявление: generichash.h:30) ---

const M128_C1: u32 = 0x239b_961b;
const M128_C2: u32 = 0xab0e_9789;
const M128_C3: u32 = 0x38b3_4ae5;
const M128_C4: u32 = 0xa1e3_8b93;

/// Канонический MurmurHash3 x86_128: результат — 16 байт, четыре
/// u32 в little-endian (`((uint32*)out)[0..4] = h1..h4` в C).
pub fn murmur_hash3_128_array(key: &[u8], seed: u32) -> [u8; 16] {
    let len = key.len();
    let nblocks = len / 16;
    let (mut h1, mut h2, mut h3, mut h4) = (seed, seed, seed, seed);

    // body
    for i in 0..nblocks {
        let b = &key[i * 16..i * 16 + 16];
        let mut k1 = u32::from_le_bytes(b[0..4].try_into().unwrap());
        let mut k2 = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let mut k3 = u32::from_le_bytes(b[8..12].try_into().unwrap());
        let mut k4 = u32::from_le_bytes(b[12..16].try_into().unwrap());

        k1 = k1.wrapping_mul(M128_C1);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(M128_C2);
        h1 ^= k1;
        h1 = h1.rotate_left(19);
        h1 = h1.wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x561c_cd1b);

        k2 = k2.wrapping_mul(M128_C2);
        k2 = k2.rotate_left(16);
        k2 = k2.wrapping_mul(M128_C3);
        h2 ^= k2;
        h2 = h2.rotate_left(17);
        h2 = h2.wrapping_add(h3);
        h2 = h2.wrapping_mul(5).wrapping_add(0x0bca_a747);

        k3 = k3.wrapping_mul(M128_C3);
        k3 = k3.rotate_left(17);
        k3 = k3.wrapping_mul(M128_C4);
        h3 ^= k3;
        h3 = h3.rotate_left(15);
        h3 = h3.wrapping_add(h4);
        h3 = h3.wrapping_mul(5).wrapping_add(0x96cd_1c35);

        k4 = k4.wrapping_mul(M128_C4);
        k4 = k4.rotate_left(18);
        k4 = k4.wrapping_mul(M128_C1);
        h4 ^= k4;
        h4 = h4.rotate_left(13);
        h4 = h4.wrapping_add(h1);
        h4 = h4.wrapping_mul(5).wrapping_add(0x32ac_3b17);
    }

    // tail: fallthrough switch(len & 15) в C.
    let tail = &key[nblocks * 16..];
    let rem = tail.len();

    if rem >= 13 {
        let mut k4: u32 = 0;
        if rem >= 15 {
            k4 ^= (tail[14] as u32) << 16;
        }
        if rem >= 14 {
            k4 ^= (tail[13] as u32) << 8;
        }
        k4 ^= tail[12] as u32;
        k4 = k4.wrapping_mul(M128_C4);
        k4 = k4.rotate_left(18);
        k4 = k4.wrapping_mul(M128_C1);
        h4 ^= k4;
    }
    if rem >= 9 {
        let mut k3: u32 = 0;
        if rem >= 12 {
            k3 ^= (tail[11] as u32) << 24;
        }
        if rem >= 11 {
            k3 ^= (tail[10] as u32) << 16;
        }
        if rem >= 10 {
            k3 ^= (tail[9] as u32) << 8;
        }
        k3 ^= tail[8] as u32;
        k3 = k3.wrapping_mul(M128_C3);
        k3 = k3.rotate_left(17);
        k3 = k3.wrapping_mul(M128_C4);
        h3 ^= k3;
    }
    if rem >= 5 {
        let mut k2: u32 = 0;
        if rem >= 8 {
            k2 ^= (tail[7] as u32) << 24;
        }
        if rem >= 7 {
            k2 ^= (tail[6] as u32) << 16;
        }
        if rem >= 6 {
            k2 ^= (tail[5] as u32) << 8;
        }
        k2 ^= tail[4] as u32;
        k2 = k2.wrapping_mul(M128_C2);
        k2 = k2.rotate_left(16);
        k2 = k2.wrapping_mul(M128_C3);
        h2 ^= k2;
    }
    if rem >= 1 {
        let mut k1: u32 = 0;
        if rem >= 4 {
            k1 ^= (tail[3] as u32) << 24;
        }
        if rem >= 3 {
            k1 ^= (tail[2] as u32) << 16;
        }
        if rem >= 2 {
            k1 ^= (tail[1] as u32) << 8;
        }
        k1 ^= tail[0] as u32;
        k1 = k1.wrapping_mul(M128_C1);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(M128_C2);
        h1 ^= k1;
    }

    // finalization
    let l = len as u32;
    h1 ^= l;
    h2 ^= l;
    h3 ^= l;
    h4 ^= l;
    h1 = h1.wrapping_add(h2).wrapping_add(h3).wrapping_add(h4);
    h2 = h2.wrapping_add(h1);
    h3 = h3.wrapping_add(h1);
    h4 = h4.wrapping_add(h1);
    h1 = fmix32(h1);
    h2 = fmix32(h2);
    h3 = fmix32(h3);
    h4 = fmix32(h4);
    h1 = h1.wrapping_add(h2).wrapping_add(h3).wrapping_add(h4);
    h2 = h2.wrapping_add(h1);
    h3 = h3.wrapping_add(h1);
    h4 = h4.wrapping_add(h1);

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&h1.to_le_bytes());
    out[4..8].copy_from_slice(&h2.to_le_bytes());
    out[8..12].copy_from_slice(&h3.to_le_bytes());
    out[12..16].copy_from_slice(&h4.to_le_bytes());
    out
}

/// `MurmurHash3_128(key, len, seed, out)`: пишет первые 16 байт в `out`.
pub fn murmur_hash3_128(key: &[u8], seed: u32, out: &mut [u8]) {
    assert!(out.len() >= 16, "MurmurHash3_128: out должен быть >= 16 байт");
    out[..16].copy_from_slice(&murmur_hash3_128_array(key, seed));
}

/// C-имя и C-сигнатура (generichash.h:30): `len` типа `int`.
#[allow(non_snake_case)]
pub fn MurmurHash3_128(key: &[u8], len: i32, seed: u32, out: &mut [u8]) {
    assert!(
        len >= 0 && (len as usize) <= key.len(),
        "MurmurHash3_128: len вне среза (в C это UB)"
    );
    murmur_hash3_128(&key[..len as usize], seed, out);
}

// --- HashString / HashStringCaseless (generichash.h:32-52) ---

/// Байты до первого NUL — Rust-аналог `strlen` из перегрузок без длины.
pub fn cstr_len(key: &[u8]) -> usize {
    key.iter().position(|&b| b == 0).unwrap_or(key.len())
}

/// `HashString(const char *pszKey, size_t len)` (сид 1047, не caseless).
pub fn hash_string_len(key: &[u8], len: usize) -> u32 {
    murmur_hash3_32_len(key, len, HASH_STRING_SEED, false)
}

/// `HashStringCaseless(const char *pszKey, size_t len)` (сид 1047, caseless).
pub fn hash_string_caseless_len(key: &[u8], len: usize) -> u32 {
    murmur_hash3_32_len(key, len, HASH_STRING_SEED, true)
}

/// `HashString(байты)` — весь срез (в C это перегрузка `ptr, len`).
pub fn hash_string(key: &[u8]) -> u32 {
    murmur_hash3_32(key, HASH_STRING_SEED, false)
}

/// `HashStringCaseless(байты)` — весь срез.
pub fn hash_string_caseless(key: &[u8]) -> u32 {
    murmur_hash3_32(key, HASH_STRING_SEED, true)
}

/// `HashString(const char *pszKey)` из C — `strlen`-семантика (до NUL).
/// В C эта перегрузка вырезана при `_MINIMUM_BUILD_`; в Rust CRT-ограничения
/// нет, поэтому функция есть безусловно.
pub fn hash_string_cstr(key: &[u8]) -> u32 {
    hash_string_len(key, cstr_len(key))
}

/// `HashStringCaseless(const char *pszKey)` из C — `strlen`-семантика.
pub fn hash_string_caseless_cstr(key: &[u8]) -> u32 {
    hash_string_caseless_len(key, cstr_len(key))
}

/// Удобство для `&str`: байты строки целиком.
pub fn hash_str(s: &str) -> u32 {
    hash_string(s.as_bytes())
}

/// Удобство для `&str`: caseless по байтам строки целиком.
pub fn hash_str_caseless(s: &str) -> u32 {
    hash_string_caseless(s.as_bytes())
}

/// C-имя и C-сигнатура перегрузки `HashString(const char*, size_t)`.
#[allow(non_snake_case)]
pub fn HashString(key: &[u8], len: usize) -> u32 {
    hash_string_len(key, len)
}

/// C-имя и C-сигнатура перегрузки `HashStringCaseless(const char*, size_t)`.
#[allow(non_snake_case)]
pub fn HashStringCaseless(key: &[u8], len: usize) -> u32 {
    hash_string_caseless_len(key, len)
}

/// `HashString` по сырому C-указателю (специализации `HashFunctor<char*>`):
/// читает до первого NUL, как `strlen` в C.
///
/// # Safety
/// `ptr` должен быть ненулевым валидным NUL-терминированным C-строковым
/// указателем на момент вызова (как и в C).
pub unsafe fn hash_string_c_ptr(ptr: *const c_char) -> u32 {
    assert!(!ptr.is_null(), "HashString: NULL по аналогии с strlen(NULL) — UB в C");
    hash_string(CStr::from_ptr(ptr).to_bytes())
}

/// `HashStringCaseless` по сырому C-указателю.
///
/// # Safety
/// См. [`hash_string_c_ptr`].
pub unsafe fn hash_string_caseless_c_ptr(ptr: *const c_char) -> u32 {
    assert!(!ptr.is_null(), "HashStringCaseless: NULL по аналогии с strlen(NULL) — UB в C");
    hash_string_caseless(CStr::from_ptr(ptr).to_bytes())
}

// --- HashInt64 / HashInt (generichash.h:54-99) ---

/// `HashInt64(uint64 h)` дословно (ветка `_MSC_VER && _M_IX86` в C — только
/// способ избежать CRT-вызова сдвига на 32-битном компиляторе; в Rust
/// `h >> 32` прямого типа).
pub fn hash_int64(h: u64) -> u32 {
    let mut h1 = (h >> 32) as u32;
    let mut k1 = h as u32;
    k1 = k1.wrapping_mul(0xcc9e_2d51);
    k1 = k1.rotate_left(15); // (k1 << 15) | (k1 >> 17)
    k1 = k1.wrapping_mul(0x1b87_3593);
    h1 ^= k1;
    h1 = h1.rotate_left(13); // (h1 << 13) | (h1 >> 19)
    h1 = h1.wrapping_mul(5).wrapping_add(0xe654_6b64);
    fmix32(h1)
}

/// `HashInt(uint32 h)` — то же, что `fmix32`.
pub fn hash_int(h: u32) -> u32 {
    fmix32(h)
}

/// C-имя (generichash.h:91).
#[allow(non_snake_case)]
pub fn HashInt(h: u32) -> u32 {
    hash_int(h)
}

/// C-имя (generichash.h:54).
#[allow(non_snake_case)]
pub fn HashInt64(h: u64) -> u32 {
    hash_int64(h)
}

// --- HashItemAsBytes / HashItem (generichash.h:103-130) ---

/// Ядро `HashItemAsBytes` по байтовому представлению: размер 4 —
/// `HashInt(LE)`, размер 8 — `HashInt64(LE)`, иначе MurmurHash3_32 с сидом 1047.
/// (C реинтерпретирует память нативно; целевой x86/LE-хост это LE.)
pub fn hash_bytes_auto(bytes: &[u8]) -> u32 {
    match bytes.len() {
        4 => hash_int(u32::from_le_bytes(bytes.try_into().unwrap())),
        8 => hash_int64(u64::from_le_bytes(bytes.try_into().unwrap())),
        _ => murmur_hash3_32(bytes, HASH_STRING_SEED, false),
    }
}

/// Безопасный источник байтов представления для [`hash_item_as_bytes`].
///
/// Реализация этого трейта заменяет в Rust C-шную связку:
/// `COMPILE_TIME_ASSERT(is_integral || is_enum || is_pointer)` в `HashItem`
/// (generichash.h:127) — тип без реализации просто не скомпилируется там,
/// где C упал бы на static_assert. Для enum реализация вручную:
/// дискриминант (`repr(u32)`/`repr(i64)` и т.п.) -> его LE-байты
/// (см. тест `enum_manual_impl`).
pub trait GenericHashItem {
    fn hash_item_as_bytes(&self) -> u32;
}

macro_rules! impl_generic_hash_item_int {
    ($($t:ty),+ $(,)?) => {
        $(impl GenericHashItem for $t {
            fn hash_item_as_bytes(&self) -> u32 {
                hash_bytes_auto(&self.to_le_bytes())
            }
        })*
    };
}
impl_generic_hash_item_int!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

impl GenericHashItem for bool {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(&[*self as u8])
    }
}

impl GenericHashItem for char {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(&(*self as u32).to_le_bytes())
    }
}

impl GenericHashItem for f32 {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(&self.to_bits().to_le_bytes())
    }
}

impl GenericHashItem for f64 {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(&self.to_bits().to_le_bytes())
    }
}

impl GenericHashItem for [u8] {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(self)
    }
}

impl<const N: usize> GenericHashItem for [u8; N] {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(self)
    }
}

impl GenericHashItem for str {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(self.as_bytes())
    }
}

impl GenericHashItem for String {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(self.as_bytes())
    }
}

impl GenericHashItem for Vec<u8> {
    fn hash_item_as_bytes(&self) -> u32 {
        hash_bytes_auto(self)
    }
}

impl<T> GenericHashItem for *const T {
    fn hash_item_as_bytes(&self) -> u32 {
        // C: sizeof(указателя) 4 -> HashInt, 8 -> HashInt64 от адреса.
        let addr = *self as usize;
        if std::mem::size_of::<usize>() == 4 {
            hash_int(addr as u32)
        } else {
            hash_int64(addr as u64)
        }
    }
}

impl<T> GenericHashItem for *mut T {
    fn hash_item_as_bytes(&self) -> u32 {
        let addr = *self as usize;
        if std::mem::size_of::<usize>() == 4 {
            hash_int(addr as u32)
        } else {
            hash_int64(addr as u64)
        }
    }
}

/// `HashItemAsBytes` для типов с [`GenericHashItem`] (безопасный путь).
pub fn hash_item_as_bytes<T: GenericHashItem + ?Sized>(item: &T) -> u32 {
    item.hash_item_as_bytes()
}

/// Дословный C-путь `HashItemAsBytes`: байты представления берутся сырой
/// памятью объекта — как `MurmurHash3_32(&item, sizeof(item), 1047)` и
/// реинтерпретации в `HashInt`/`HashInt64` в C.
///
/// # Safety
/// Вызывающий гарантирует, что все `size_of_val(item)` байт инициализированы
/// (для паддинга-структур — что паддинг тоже определён, как требует C-версия
/// `HashFunctorUnPaddedStructure`). Для паддящихся типов безопасный путь —
/// ручная реализация [`GenericHashItem`].
pub unsafe fn hash_item_as_bytes_raw<T: ?Sized>(item: &T) -> u32 {
    let bytes = std::slice::from_raw_parts(
        item as *const T as *const u8,
        std::mem::size_of_val(item),
    );
    hash_bytes_auto(bytes)
}

/// `HashItem` (generichash.h:116-130): в C — `HashItemAsBytes` плюс
/// compile-time assert на integral/enum/pointer; здесь тот же assert
/// выражен требованием трейта [`GenericHashItem`].
pub fn hash_item<T: GenericHashItem + ?Sized>(item: &T) -> u32 {
    hash_item_as_bytes(item)
}

/// C-имя шаблонной функции (generichash.h:116).
#[allow(non_snake_case)]
pub fn HashItem<T: GenericHashItem + ?Sized>(item: &T) -> u32 {
    hash_item(item)
}

/// C-имя шаблонной функции (generichash.h:104).
#[allow(non_snake_case)]
pub fn HashItemAsBytes<T: GenericHashItem + ?Sized>(item: &T) -> u32 {
    hash_item_as_bytes(item)
}

// --- HashFunctor<T> (generichash.h:133-182) ---

/// Аналог функторов `HashFunctor<...>` из C: объект с оператором вызова.
/// `call` — дословный `operator()(...) const` из C++.
pub trait HashFunctor<Key: ?Sized> {
    /// `typedef uint32 TargetType` в C.
    type TargetType;
    fn hash(&self, key: &Key) -> Self::TargetType;
    /// `operator()` в C.
    fn call(&self, key: &Key) -> Self::TargetType {
        self.hash(key)
    }
}

/// Общий `HashFunctor<T>` (generichash.h:133-141): хэш через
/// [`hash_item`] (трейт [`GenericHashItem`] вместо C-шного
/// `COMPILE_TIME_ASSERT`).
///
/// Внимание: в C++ `HashFunctor<char*>`/`HashFunctor<const char*>` —
/// специализации, перехватывающие строковые ключи. В Rust специализаций
/// нет: для C-строковых ключей надо явно брать [`HashFunctorCharPtr`] /
/// [`HashFunctorConstCharPtr`]; `HashFunctorDefault<*const c_char>`
/// захэширует адрес указателя, а не содержимое строки.
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorDefault<T: ?Sized>(pub PhantomData<T>);

impl<T: ?Sized> HashFunctorDefault<T> {
    pub fn new() -> Self {
        HashFunctorDefault(PhantomData)
    }
}

impl<T: ?Sized + GenericHashItem> HashFunctor<T> for HashFunctorDefault<T> {
    type TargetType = u32;
    fn hash(&self, key: &T) -> u32 {
        hash_item(key)
    }
}

/// `HashFunctorUnpaddedStructure<T>` (generichash.h:173-181): хэш по сырым
/// байтам представления (`HashItemAsBytes` без integral-assert) — для
/// структур без паддинга. Реализация использует
/// [`hash_item_as_bytes_raw`], см. требования безопасности там.
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorUnpaddedStructure<T: ?Sized>(pub PhantomData<T>);

impl<T: ?Sized> HashFunctorUnpaddedStructure<T> {
    pub fn new() -> Self {
        HashFunctorUnpaddedStructure(PhantomData)
    }
}

impl<T: ?Sized> HashFunctor<T> for HashFunctorUnpaddedStructure<T> {
    type TargetType = u32;
    fn hash(&self, key: &T) -> u32 {
        // SAFETY: контракт этого функтора в C — структура без паддинга;
        // вызывающий обязан передать полностью инициализированный объект.
        unsafe { hash_item_as_bytes_raw(key) }
    }
}

/// Специализация `HashFunctor<char *>` (generichash.h:144-152): хэш
/// содержимого C-строки (`HashString`, strlen-семантика), НЕ адреса.
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorCharPtr;

impl HashFunctor<*const c_char> for HashFunctorCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &*const c_char) -> u32 {
        // SAFETY: контракт специализации в C — валидная NUL-строка.
        unsafe { hash_string_c_ptr(*key) }
    }
}

impl HashFunctor<*mut c_char> for HashFunctorCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &*mut c_char) -> u32 {
        // SAFETY: контракт специализации в C — валидная NUL-строка.
        unsafe { hash_string_c_ptr(*key as *const c_char) }
    }
}

impl HashFunctor<[u8]> for HashFunctorCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &[u8]) -> u32 {
        hash_string(key)
    }
}

impl HashFunctor<str> for HashFunctorCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &str) -> u32 {
        hash_string(key.as_bytes())
    }
}

/// Специализация `HashFunctor<const char *>` (generichash.h:154-162) —
/// в C тело идентично `char *`-специализации (`HashString` от строки).
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorConstCharPtr;

impl HashFunctor<*const c_char> for HashFunctorConstCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &*const c_char) -> u32 {
        // SAFETY: контракт специализации в C — валидная NUL-строка.
        unsafe { hash_string_c_ptr(*key) }
    }
}

impl HashFunctor<[u8]> for HashFunctorConstCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &[u8]) -> u32 {
        hash_string(key)
    }
}

impl HashFunctor<str> for HashFunctorConstCharPtr {
    type TargetType = u32;
    fn hash(&self, key: &str) -> u32 {
        hash_string(key.as_bytes())
    }
}

/// `HashFunctorStringCaseless` (generichash.h:164-171): caseless-хэш строки.
/// Для C-указателей — strlen-семантика (`HashStringCaseless(const char*)`),
/// для срезов/`str` — по всем байтам ключа.
#[derive(Debug, Clone, Copy, Default)]
pub struct HashFunctorStringCaseless;

impl HashFunctor<*const c_char> for HashFunctorStringCaseless {
    type TargetType = u32;
    fn hash(&self, key: &*const c_char) -> u32 {
        // SAFETY: контракт в C — валидная NUL-строка.
        unsafe { hash_string_caseless_c_ptr(*key) }
    }
}

impl HashFunctor<*mut c_char> for HashFunctorStringCaseless {
    type TargetType = u32;
    fn hash(&self, key: &*mut c_char) -> u32 {
        // SAFETY: контракт в C — валидная NUL-строка.
        unsafe { hash_string_caseless_c_ptr(*key as *const c_char) }
    }
}

impl HashFunctor<[u8]> for HashFunctorStringCaseless {
    type TargetType = u32;
    fn hash(&self, key: &[u8]) -> u32 {
        hash_string_caseless(key)
    }
}

impl HashFunctor<str> for HashFunctorStringCaseless {
    type TargetType = u32;
    fn hash(&self, key: &str) -> u32 {
        hash_string_caseless(key.as_bytes())
    }
}

impl HashFunctor<String> for HashFunctorStringCaseless {
    type TargetType = u32;
    fn hash(&self, key: &String) -> u32 {
        hash_string_caseless(key.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn empty_and_seed_vectors() {
        // Пустой ключ, seed 0: fmix32(0) == 0 для обеих форм.
        assert_eq!(murmur_hash3_32(b"", 0, false), 0);
        assert_eq!(murmur_hash3_32(b"", 0, true), 0);
        assert_eq!(murmur_hash3_128_array(b"", 0), [0u8; 16]);
        assert_eq!(fmix32(0), 0);
        assert_eq!(hash_int(0), 0);
    }

    #[test]
    fn known_string_vectors() {
        // Сверено с независимой реализацией эталонного MurmurHash3
        // x86_32/x86_128 (Austin Appleby) и с известным вектором 'a'/0.
        assert_eq!(murmur_hash3_32(b"a", 0, false), 0x3c25_69b2);
        assert_eq!(murmur_hash3_32(b"hello", 0, false), 0x248b_fa47);
        assert_eq!(murmur_hash3_32(b"hello", 1047, false), 0xd200_33c8);
        assert_eq!(hash_string(b"Hello"), 0xf0a1_e3c5);
        assert_eq!(hash_string_caseless(b"Hello"), 0x3f37_124e);
        assert_eq!(hash_string_caseless(b"HELLO"), 0x3f37_124e);
        assert_eq!(
            murmur_hash3_128_array(b"hello", 0),
            [
                0xa0, 0x44, 0x24, 0x2b, 0xf7, 0xde, 0x91, 0xdb, 0xb6, 0x31, 0xdb, 0x9a, 0xb6, 0x31,
                0xdb, 0x9a
            ]
        );
    }

    #[test]
    fn caseless_mask_semantics() {
        // Caseless: регистр не важен на любой длине (body и хвост).
        for (lo, up) in [
            ("a", "A"),
            ("ab", "AB"),
            ("abc", "ABC"),
            ("abcd", "ABCD"),
            ("abcde", "ABCDE"),
            ("hello world", "HELLO WORLD"),
            ("HeLlO WoRlD 123!", "hElLo wOrLd 123!"),
        ] {
            assert_eq!(
                hash_string_caseless(lo.as_bytes()),
                hash_string_caseless(up.as_bytes()),
                "{lo} vs {up}"
            );
            assert_eq!(hash_str_caseless(lo), hash_str_caseless(up));
        }
        // Обычный хэш регистр различает.
        assert_ne!(hash_string(b"Hello"), hash_string(b"HELLO"));
        // Совпадает с обычным только на чистых A-Z: маска 0xDFDFDFDF
        // безусловна и сбрасывает бит 5 у ЛЮБОГО байта (пробел 0x20,
        // цифры 0x30-0x39 и т.п. тоже меняются) — это valve'овская
        // семантика как есть, не «правильный» toupper.
        assert_eq!(
            hash_string_caseless(b"HELLOWORLD"),
            hash_string(b"HELLOWORLD")
        );
        assert_ne!(
            hash_string_caseless(b"HELLO WORLD"),
            hash_string(b"HELLO WORLD")
        );
    }

    #[test]
    fn len_and_cstr_variants() {
        assert_eq!(hash_string_len(b"Hello\0junk", 5), hash_string(b"Hello"));
        assert_eq!(hash_string_cstr(b"Hello\0junk"), hash_string(b"Hello"));
        assert_eq!(
            hash_string_caseless_cstr(b"HeLLo\0junk"),
            hash_string_caseless(b"HELLO")
        );
        assert_eq!(HashString(b"Hello", 5), hash_string(b"Hello"));
        assert_eq!(MurmurHash3_32(b"Hello", 5, 1047, false), hash_string(b"Hello"));
        assert_eq!(cstr_len(b"abc"), 3);
        assert_eq!(cstr_len(b"a\0c"), 1);
    }

    #[test]
    fn int_vectors() {
        assert_eq!(hash_int(42), fmix32(42));
        assert_eq!(HashInt(42), hash_int(42));
        // HashInt64(0): k1=0, h1 становится 0xe6546b64, далее fmix.
        assert_eq!(hash_int64(0), 0xff19_274a);
        assert_eq!(HashInt64(0), hash_int64(0));
        assert_eq!(hash_int64(42), 0x3e33_aef8);
        assert_eq!(hash_int64(0xdead_beef_cafe_f00d), 0x73f4_5cd7);
    }

    #[test]
    fn int128_out_layout() {
        let mut out = [0xffu8; 20];
        MurmurHash3_128(b"hello", 5, 0, &mut out);
        assert_eq!(&out[..16], &murmur_hash3_128_array(b"hello", 0)[..]);
        assert!(out[16..].iter().all(|&b| b == 0xff));
        let mut out2 = [0u8; 16];
        murmur_hash3_128(b"hello", 0, &mut out2);
        assert_eq!(out2, murmur_hash3_128_array(b"hello", 0));
    }

    #[test]
    fn item_size_dispatch() {
        assert_eq!(hash_item(&42u32), hash_int(42));
        assert_eq!(hash_item(&42u64), hash_int64(42));
        assert_eq!(hash_item(&(-1i32)), hash_int(u32::MAX));
        assert_eq!(hash_item(&(-1i64)), hash_int64(u64::MAX));
        assert_eq!(
            hash_item(&[1u8, 2, 3]),
            murmur_hash3_32(&[1, 2, 3], HASH_STRING_SEED, false)
        );
        assert_eq!(hash_item(&[1u8, 2, 3, 4]), hash_int(0x0403_0201));
        assert_eq!(hash_item("abc"), murmur_hash3_32(b"abc", HASH_STRING_SEED, false));
    }

    #[test]
    fn functor_default_and_unpadded() {
        let f = HashFunctorDefault::<u32>::new();
        assert_eq!(f.hash(&7), hash_int(7));
        assert_eq!(f.call(&7), hash_int(7));

        #[repr(C)]
        struct Pair {
            a: u32,
            b: u32,
        }
        let p = Pair { a: 0x1111_2222, b: 0x3333_4444 };
        // Unpadded 8 байт: LE-значение a | b<<32 -> HashInt64.
        let expect = hash_int64(0x3333_4444_1111_2222u64);
        // SAFETY: Pair полностью инициализирован, паддинга нет (repr(C), два u32).
        assert_eq!(unsafe { hash_item_as_bytes_raw(&p) }, expect);
        let fu = HashFunctorUnpaddedStructure::<Pair>::new();
        assert_eq!(fu.call(&p), expect);
    }

    #[test]
    fn functor_string_specializations() {
        let cs = CString::new("Hello").unwrap();
        let ptr = cs.as_ptr();
        let f = HashFunctorConstCharPtr;
        assert_eq!(f.hash(&ptr), hash_string(b"Hello"));
        assert_eq!(f.call(&ptr), hash_string(b"Hello"));
        let fm = HashFunctorCharPtr;
        assert_eq!(fm.hash(&ptr), hash_string(b"Hello"));
        // Мутабельный указатель идёт тем же путём.
        let mptr = cs.as_ptr() as *mut c_char;
        assert_eq!(fm.hash(&mptr), hash_string(b"Hello"));

        let fc = HashFunctorStringCaseless;
        assert_eq!(fc.hash(&ptr), hash_string_caseless(b"HELLO"));
        assert_eq!(fc.hash("HeLLo"), hash_string_caseless(b"HELLO"));
        assert_eq!(fc.hash(&b"HeLLo"[..]), hash_string_caseless(b"HELLO"));
        assert_eq!(fc.call(&String::from("HeLLo")), hash_string_caseless(b"HELLO"));

        // SAFETY: валидная NUL-строка из CString выше.
        assert_eq!(unsafe { hash_string_c_ptr(ptr) }, hash_string(b"Hello"));
        assert_eq!(
            unsafe { hash_string_caseless_c_ptr(ptr) },
            hash_string_caseless(b"HELLO")
        );
    }

    #[test]
    fn enum_manual_impl() {
        #[derive(Clone, Copy)]
        #[repr(u32)]
        enum Color {
            Red = 0,
            Green = 1,
            Blue = 42,
        }
        // C-паттерн для is_enum: дискриминант как представление enum'а.
        impl GenericHashItem for Color {
            fn hash_item_as_bytes(&self) -> u32 {
                hash_bytes_auto(&(*self as u32).to_le_bytes())
            }
        }
        assert_eq!(hash_item(&Color::Red), hash_int(0));
        assert_eq!(hash_item(&Color::Blue), hash_int(42));
        let f = HashFunctorDefault::<Color>::new();
        assert_eq!(f.call(&Color::Green), hash_int(1));
    }
}
