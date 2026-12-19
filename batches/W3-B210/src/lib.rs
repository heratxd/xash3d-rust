//! Порт `xash3d/mainui/miniutl/minbase_endian.h` (187 строк) — endianness helpers.
//!
//! Семантика C++: `WordSwapC`/`DWordSwapC`/`QWordSwapC` — чистый byte-swap
//! (на x86/x64 это rotate/bswap), `Big*`/`Little*` — условные (compile-time по
//! `__BYTE_ORDER`, плюс runtime-fallback ветка при неизвестном порядке байтов):
//! на little-endian хосте `Big*` свапают, `Little*` — identity, и наоборот.
//! В Rust это ровно `to_be()`/`to_le()` (и побитовые варианты для `f32`),
//! поэтому поведение одинаково на обоих порядках байтов.

/// dedup: `typedef short int16` (miniutl.h:171)
pub type Int16 = i16;
/// dedup: `typedef uint16_t uint16` (miniutl.h:172)
pub type Uint16 = u16;
/// dedup: `typedef int32_t int32` (miniutl.h:174)
pub type Int32 = i32;
/// dedup: `typedef uint32_t uint32` (miniutl.h:175)
pub type Uint32 = u32;
/// dedup: `typedef uint64_t uint64` (miniutl.h:178)
pub type Uint64 = u64;
/// dedup: `typedef int64_t int64` (miniutl.h:177)
pub type Int64 = i64;

/// dedup: `#define __LITTLE_ENDIAN 4321` (_WIN32 ветка, minbase_endian.h:75)
pub const LITTLE_ENDIAN: i32 = 4321;
/// dedup: `#define __BIG_ENDIAN 1234` (minbase_endian.h:76)
pub const BIG_ENDIAN: i32 = 1234;
/// dedup: `#define __BYTE_ORDER __LITTLE_ENDIAN` на _WIN32 (minbase_endian.h:77);
/// здесь — по `target_endian` компилятора.
pub const BYTE_ORDER: i32 = if cfg!(target_endian = "big") {
    BIG_ENDIAN
} else {
    LITTLE_ENDIAN
};

//-----------------------------------------------------------------------------
// Basic swaps (WordSwapC / DWordSwapC / QWordSwapC, minbase_endian.h:21-68)
//-----------------------------------------------------------------------------

/// Аналог шаблонного `WordSwapC<T>` при `sizeof(T) == 2`:
/// `(temp << 8) | (temp >> 8)` == `swap_bytes()`.
pub trait WordSwapC: Copy {
    fn word_swap_c(self) -> Self;
}
impl WordSwapC for u16 {
    fn word_swap_c(self) -> Self {
        self.swap_bytes()
    }
}
impl WordSwapC for i16 {
    fn word_swap_c(self) -> Self {
        self.swap_bytes()
    }
}

/// Аналог шаблонного `DWordSwapC<T>` при `sizeof(T) == 4`:
/// `__builtin_bswap32` == `swap_bytes()`. Для `f32` — побитовый свап
/// (именно так `BigFloat`/`LittleFloat` применяют `DWordSwap` к float).
pub trait DWordSwapC: Copy {
    fn dword_swap_c(self) -> Self;
}
impl DWordSwapC for u32 {
    fn dword_swap_c(self) -> Self {
        self.swap_bytes()
    }
}
impl DWordSwapC for i32 {
    fn dword_swap_c(self) -> Self {
        self.swap_bytes()
    }
}
impl DWordSwapC for f32 {
    fn dword_swap_c(self) -> Self {
        Self::from_bits(self.to_bits().swap_bytes())
    }
}

/// Аналог шаблонного `QWordSwapC<T>` при `sizeof(T) == 8`:
/// `__builtin_bswap64` == `swap_bytes()`.
pub trait QWordSwapC: Copy {
    fn qword_swap_c(self) -> Self;
}
impl QWordSwapC for u64 {
    fn qword_swap_c(self) -> Self {
        self.swap_bytes()
    }
}
impl QWordSwapC for i64 {
    fn qword_swap_c(self) -> Self {
        self.swap_bytes()
    }
}
impl QWordSwapC for f64 {
    fn qword_swap_c(self) -> Self {
        Self::from_bits(self.to_bits().swap_bytes())
    }
}

/// `WordSwapC<T>` (minbase_endian.h:22).
pub fn word_swap_c<T: WordSwapC>(w: T) -> T {
    w.word_swap_c()
}
/// `DWordSwapC<T>` (minbase_endian.h:37).
pub fn dword_swap_c<T: DWordSwapC>(dw: T) -> T {
    dw.dword_swap_c()
}
/// `QWordSwapC<T>` (minbase_endian.h:55).
pub fn qword_swap_c<T: QWordSwapC>(dw: T) -> T {
    dw.qword_swap_c()
}

/// `#define WordSwap WordSwapC` (minbase_endian.h:70).
pub fn word_swap<T: WordSwapC>(w: T) -> T {
    word_swap_c(w)
}
/// `#define DWordSwap DWordSwapC` (minbase_endian.h:71).
pub fn dword_swap<T: DWordSwapC>(dw: T) -> T {
    dword_swap_c(dw)
}
/// `#define QWordSwap QWordSwapC` (minbase_endian.h:72).
pub fn qword_swap<T: QWordSwapC>(dw: T) -> T {
    qword_swap_c(dw)
}

//-----------------------------------------------------------------------------
// Big*/Little* (minbase_endian.h:84-133). LE-ветка: Big* = swap, Little* =
// identity; BE-ветка — наоборот; #else-ветка (неизвестный порядок) выбирает
// рантайм-тестом `*(char*)&test == 1`. `to_be()`/`to_le()` дают ту же
// семантику на любом хосте.
//-----------------------------------------------------------------------------

/// `BigInt16(val)` — `WordSwap(val)` на LE, identity на BE.
pub fn big_int16(val: i16) -> i16 {
    val.to_be()
}
/// `BigWord(val)` — `WordSwap(val)` на LE, identity на BE.
pub fn big_word(val: u16) -> u16 {
    val.to_be()
}
/// `BigInt32(val)` — `DWordSwap(val)` на LE, identity на BE.
pub fn big_int32(val: i32) -> i32 {
    val.to_be()
}
/// `BigDWord(val)` — `DWordSwap(val)` на LE, identity на BE.
pub fn big_dword(val: u32) -> u32 {
    val.to_be()
}
/// `BigQWord(val)` — `QWordSwap(val)` на LE, identity на BE.
pub fn big_qword(val: u64) -> u64 {
    val.to_be()
}
/// `BigFloat(val)` — `DWordSwap(val)` на LE, identity на BE (побитово).
pub fn big_float(val: f32) -> f32 {
    f32::from_bits(val.to_bits().to_be())
}
/// `LittleInt16(val)` — identity на LE, `WordSwap(val)` на BE.
pub fn little_int16(val: i16) -> i16 {
    val.to_le()
}
/// `LittleWord(val)` — identity на LE, `WordSwap(val)` на BE.
pub fn little_word(val: u16) -> u16 {
    val.to_le()
}
/// `LittleInt32(val)` — identity на LE, `DWordSwap(val)` на BE.
pub fn little_int32(val: i32) -> i32 {
    val.to_le()
}
/// `LittleDWord(val)` — identity на LE, `DWordSwap(val)` на BE.
pub fn little_dword(val: u32) -> u32 {
    val.to_le()
}
/// `LittleQWord(val)` — identity на LE, `QWordSwap(val)` на BE.
pub fn little_qword(val: u64) -> u64 {
    val.to_le()
}
/// `LittleFloat(val)` — identity на LE, `DWordSwap(val)` на BE (побитово).
pub fn little_float(val: f32) -> f32 {
    f32::from_bits(val.to_bits().to_le())
}

//-----------------------------------------------------------------------------
// Load/Store little-endian (minbase_endian.h:135-185). BE-ветка —
// byte-reverse intrinsics (`__lwbrx`/`__stwbrx`/`__ldbrx`/`__stdbrx` и
// `__loadwordbytereverse` и т.д.); остальные ветки — `LittleDWord(base[i])`.
// Итоговая семантика всюду одна: значение, прочитанное/записанное как
// little-endian из памяти хоста, т.е. `to_le()` поверх хост-значения.
//-----------------------------------------------------------------------------

/// `LoadLittleDWord(base, dwordIndex)`.
/// Паника при выходе за границы — вместо UB в C++.
pub fn load_little_dword(base: &[u32], dword_index: usize) -> u32 {
    little_dword(base[dword_index])
}
/// `StoreLittleDWord(base, dwordIndex, dword)`.
pub fn store_little_dword(base: &mut [u32], dword_index: usize, dword: u32) {
    base[dword_index] = little_dword(dword);
}
/// `LoadLittleInt64(base, nWordIndex)` — в C++ существует только в BE-ветке
/// (minbase_endian.h:146-154, 165-173); здесь доступен безусловно, с той же
/// byte-reverse семантикой. NB: generic BE-подветка в исходнике считает
/// смещение как `nWordIndex<<2` (minbase_endian.h:167,172) — для 64-бит это
/// сдвиг на 4 байта вместо 8, по-видимому баг; в Rust индекс — элемент слайса.
pub fn load_little_int64(base: &[u64], n_word_index: usize) -> u64 {
    base[n_word_index].to_le()
}
/// `StoreLittleInt64(base, nWordIndex, nWord)` — см. `load_little_int64`.
pub fn store_little_int64(base: &mut [u64], n_word_index: usize, n_word: u64) {
    base[n_word_index] = n_word.to_le();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_swap_values() {
        assert_eq!(word_swap_c(0x1234u16), 0x3412);
        assert_eq!(word_swap_c(0x1234u16), (0x1234u16 << 8) | (0x1234u16 >> 8));
        assert_eq!(word_swap_c(0x0102i16), 0x0201);
        assert_eq!(word_swap_c(-1i16), -1);
        assert_eq!(word_swap(word_swap_c(0xABCDu16)), 0xABCD);
    }

    #[test]
    fn dword_swap_values() {
        assert_eq!(dword_swap_c(0x1234_5678u32), 0x7856_3412);
        assert_eq!(dword_swap_c(0x1234_5678i32), 0x7856_3412);
        assert_eq!(dword_swap(0u32), 0);
        assert_eq!(dword_swap(dword_swap_c(0xDEAD_BEEFu32)), 0xDEAD_BEEF);
        // f32: свап битов 0x3F80_0000 (1.0) -> байты 3F 80 00 00 -> 00 00 80 3F
        assert_eq!(dword_swap_c(1.0f32).to_bits(), 0x0000_803F);
    }

    #[test]
    fn qword_swap_values() {
        assert_eq!(qword_swap_c(0x0123_4567_89AB_CDEFu64), 0xEFCD_AB89_6745_2301);
        assert_eq!(qword_swap_c(0x0123_4567_89AB_CDEFu64), 0x0123_4567_89AB_CDEFu64.swap_bytes());
        assert_eq!(qword_swap(qword_swap_c(0x0123_4567_89AB_CDEFu64)), 0x0123_4567_89AB_CDEFu64);
        assert_eq!(qword_swap_c(-1i64), -1);
        assert_eq!(qword_swap_c(1.0f64).to_bits(), 0x0000_0000_0000_F03F);
    }

    #[test]
    fn big_little_are_to_be_to_le() {
        assert_eq!(big_int16(0x1234), 0x1234i16.to_be());
        assert_eq!(big_word(0x1234), 0x1234u16.to_be());
        assert_eq!(big_int32(0x1234_5678), 0x1234_5678i32.to_be());
        assert_eq!(big_dword(0x1234_5678), 0x1234_5678u32.to_be());
        assert_eq!(big_qword(0x0123_4567_89AB_CDEF), 0x0123_4567_89AB_CDEFu64.to_be());
        assert_eq!(little_int16(0x1234), 0x1234i16.to_le());
        assert_eq!(little_word(0x1234), 0x1234u16.to_le());
        assert_eq!(little_int32(0x1234_5678), 0x1234_5678i32.to_le());
        assert_eq!(little_dword(0x1234_5678), 0x1234_5678u32.to_le());
        assert_eq!(little_qword(0x0123_4567_89AB_CDEF), 0x0123_4567_89AB_CDEFu64.to_le());
    }

    #[test]
    fn big_little_host_semantics() {
        // LE-хост: Big* свапает, Little* identity; BE-хост — наоборот.
        let le = cfg!(target_endian = "little");
        assert_eq!(big_word(0x1234), if le { 0x3412 } else { 0x1234 });
        assert_eq!(little_word(0x1234), if le { 0x1234 } else { 0x3412 });
        assert_eq!(big_dword(0x1234_5678), if le { 0x7856_3412 } else { 0x1234_5678 });
        assert_eq!(little_dword(0x1234_5678), if le { 0x1234_5678 } else { 0x7856_3412 });
        assert_eq!(big_float(1.0).to_bits(), if le { 0x0000_803F } else { 0x3F80_0000 });
        assert_eq!(little_float(1.0).to_bits(), if le { 0x3F80_0000 } else { 0x0000_803F });
    }

    #[test]
    fn big_little_roundtrip() {
        // big/little — не обратные друг другу численно: на LE big=swap,
        // little=id; на BE наоборот. Инволюции: big∘big = little∘little = id,
        // а перекрёстная композиция little∘big = big∘little = чистый swap
        // на ЛЮБОМ хосте.
        for v in [0u16, 1, 0x1234, 0xFFFF, 0x8000] {
            assert_eq!(big_word(big_word(v)), v);
            assert_eq!(little_word(little_word(v)), v);
            assert_eq!(little_word(big_word(v)), word_swap_c(v));
            assert_eq!(big_word(little_word(v)), word_swap_c(v));
        }
        for v in [0u32, 1, 0x1234_5678, 0xDEAD_BEEF, 0x8000_0000] {
            assert_eq!(big_dword(big_dword(v)), v);
            assert_eq!(little_dword(little_dword(v)), v);
            assert_eq!(little_dword(big_dword(v)), dword_swap_c(v));
            assert_eq!(big_dword(little_dword(v)), dword_swap_c(v));
        }
        for v in [0i16, -1, 0x0102, i16::MIN, i16::MAX] {
            assert_eq!(big_int16(big_int16(v)), v);
            assert_eq!(little_int16(little_int16(v)), v);
            assert_eq!(little_int16(big_int16(v)), word_swap_c(v));
        }
        for v in [0u64, 1, 0x0123_4567_89AB_CDEF, u64::MAX] {
            assert_eq!(big_qword(big_qword(v)), v);
            assert_eq!(little_qword(little_qword(v)), v);
            assert_eq!(little_qword(big_qword(v)), qword_swap_c(v));
            assert_eq!(big_qword(little_qword(v)), qword_swap_c(v));
        }
        for v in [0.0f32, 1.0, -2.5, 3.14159] {
            assert_eq!(big_float(big_float(v)).to_bits(), v.to_bits());
            assert_eq!(little_float(little_float(v)).to_bits(), v.to_bits());
            assert_eq!(little_float(big_float(v)).to_bits(), dword_swap_c(v).to_bits());
            assert_eq!(big_float(little_float(v)).to_bits(), dword_swap_c(v).to_bits());
        }
    }

    #[test]
    fn load_store_little_dword() {
        let mut buf = [0u32; 4];
        store_little_dword(&mut buf, 2, 0x1234_5678);
        assert_eq!(buf[2], 0x1234_5678u32.to_le());
        // Пара store/load согласована: память хранит little-endian байты,
        // load возвращает исходное значение на любом хосте.
        assert_eq!(load_little_dword(&buf, 2), 0x1234_5678);
        assert_eq!(buf[2].to_le(), little_dword(buf[2]));
        let mut b2 = [0u32; 1];
        store_little_dword(&mut b2, 0, 0xAABB_CCDD);
        assert_eq!(load_little_dword(&b2, 0), 0xAABB_CCDD);
    }

    #[test]
    fn load_store_little_int64() {
        let mut buf = [0u64; 3];
        store_little_int64(&mut buf, 1, 0x0123_4567_89AB_CDEF);
        assert_eq!(buf[1], 0x0123_4567_89AB_CDEFu64.to_le());
        assert_eq!(load_little_int64(&buf, 1), 0x0123_4567_89AB_CDEF);
        assert_eq!(load_little_int64(&buf, 0), 0);
    }

    #[test]
    fn byte_order_const() {
        if cfg!(target_endian = "little") {
            assert_eq!(BYTE_ORDER, LITTLE_ENDIAN);
        } else {
            assert_eq!(BYTE_ORDER, BIG_ENDIAN);
        }
        assert_eq!((LITTLE_ENDIAN, BIG_ENDIAN), (4321, 1234));
    }
}
