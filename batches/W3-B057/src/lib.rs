//! Порт `xash3d/engine/common/soundlib/libmpg/getbits.h` (76 строк):
//! компактный bit-reader из mpg123 (версия Uncle Mike/Xash3D).
//!
//! Все макросы и единственная функция оригинала перенесены реально, с той же
//! порядком операций, усечениями и продвижением указателя:
//! `backbits`, `getbitoffset`, `getbyte`, `skipbits`, `getbits_fast`,
//! `get1bit`, `BITSHIFT`, `REFRESH_MASK` и `getbits`.
//!
//! Локальный dedup-тип состояния (свести к скелету движка при интеграции):
//! - [`GetbitsFrame`] — dedup-to-skeleton: локальный stand-in для полей
//!   `mpg123_handle_t` `{ int bitindex; byte *wordpointer; ulong ultmp;
//!   byte uctmp; }` (`mpg123.h`). Сырой указатель `wordpointer` заменён
//!   парой «полный буфер + `wordpointer_offset`», чтобы `backbits` мог
//!   двигаться назад так же, как C-указатель.
//! - [`Byte`]/[`byte`], [`Ulong`]/[`ulong`], [`Uint`]/[`uint`],
//!   [`Long`]/[`long`] — dedup алиасов `byte`/`ulong`/`uint`/`long`
//!   (`mpg123.h`: `unsigned char` / `unsigned long` / `unsigned int` /
//!   `long`); для `ulong`/`uint`/`long` взяты `core::ffi::c_*`, т.е.
//!   ширина следует за C `unsigned long`/`unsigned int`/`long` платформы
//!   (на Linux LP64: 64/32/64 бит).
//!
//! Расхождения с C только там, где C даёт UB:
//! - чтение за пределами буфера в C — UB/мусор; здесь panic среза
//!   (пре-кондишн: `getbits`/`skipbits` читают 3 байта lookahead от
//!   `wordpointer`, `getbits_fast` — 2, `get1bit`/`getbyte` — 1);
//! - сдвиги вне допустимых диапазонов (`nob` вне `0..=24` у
//!   `getbits`/`skipbits`, отрицательный `nob`, `bitindex` вне `0..7`)
//!   в C — UB; здесь `wrapping_shl`/`wrapping_shr` (маска сдвига по
//!   ширине слова), для валидных диапазонов результат совпадает с C.
//! - `wordpointer` перед началом буфера (C: указатель вне объекта) —
//!   panic при следующем обращении; пре-кондишн вызывающих — откат
//!   только в пределах буфера (в `parse.c` для этого копируют backstep).
//!
//! Остальные детали совпадают байт-в-байт: `getbits` не трогает
//! `ultmp` (локальный `rval`), `skipbits`/`getbits_fast`/`get1bit`
//! пишут `ultmp`/`uctmp`, `REFRESH_MASK` безусловно декрементит
//! `part2remain` на 8 за каждый взятый байт (может уйти в минус —
//! разбирается вызывающим, как в `layer3.c`).

#![forbid(unsafe_code)]

/// C: `byte` (`mpg123.h`). dedup-to-skeleton: алиас, при интеграции
/// заменить на общий тип скелета.
pub type Byte = u8;
/// C: `byte`. dedup (см. [`Byte`]).
#[allow(non_camel_case_types)]
pub type byte = Byte;

/// C: `ulong` = `unsigned long` (`mpg123.h`).
/// dedup-to-skeleton: `c_ulong` повторяет ширину C-платформы.
pub type Ulong = core::ffi::c_ulong;
/// C: `ulong`. dedup (см. [`Ulong`]).
#[allow(non_camel_case_types)]
pub type ulong = Ulong;

/// C: `uint` = `unsigned int` (`mpg123.h`).
/// dedup-to-skeleton: `c_uint` повторяет ширину C-платформы.
pub type Uint = core::ffi::c_uint;
/// C: `uint`. dedup (см. [`Uint`]).
#[allow(non_camel_case_types)]
pub type uint = Uint;

/// C: `long` (`mpg123.h`, в `layer3.c` это тип локального `mask`).
/// dedup-to-skeleton: `c_long` повторяет ширину C-платформы.
pub type Long = core::ffi::c_long;
/// C: `long`. dedup (см. [`Long`]).
#[allow(non_camel_case_types)]
pub type long = Long;

/// C: `#define BITSHIFT ((sizeof(long) - 1) * 8)` — 56 на LP64, 24 на
/// ILP32. Комментарий оригинала: «24 is enough because tab13 has max.
/// a 19 bit huffvector» — константа выше именно платформенная.
pub const BITSHIFT: u32 = ((core::mem::size_of::<Ulong>() - 1) * 8) as u32;

// ---------------------------------------------------------------------------
// GetbitsFrame (dedup-to-skeleton)
// ---------------------------------------------------------------------------

/// Bit-reader состояние (dedup-to-skeleton: локальный stand-in для
/// bitstream-полей `mpg123_handle_t`).
///
/// Соответствие C-полям:
/// - `buffer` + `wordpointer_offset` — `byte *wordpointer` в полном
///   буфере (`bsbuf`): `wordpointer_offset` — индекс текущего байта,
///   может временно уходить назад в `backbits`;
/// - `bitindex` — `int bitindex`: инвариант снаружи макросов `0..=7`
///   (внутри `backbits` на один шаг может стать отрицательным);
/// - `ultmp` / `uctmp` — временное хранилище `getbits`-макросов.
#[derive(Debug)]
pub struct GetbitsFrame<'a> {
    /// Полный backing-буфер (C: `bsbuf`, на который указывает
    /// `wordpointer`).
    pub buffer: &'a mut [u8],
    /// Индекс `wordpointer` в [`Self::buffer`] (со знаком: `backbits`
    /// двигает его назад).
    pub wordpointer_offset: isize,
    /// C: `int bitindex` — бит внутри текущего байта, инвариант `0..=7`.
    pub bitindex: i32,
    /// C: `ulong ultmp` — временное хранилище `skipbits`/`getbits_fast`.
    pub ultmp: Ulong,
    /// C: `byte uctmp` — временное хранилище `get1bit`.
    pub uctmp: Byte,
}

impl<'a> GetbitsFrame<'a> {
    /// `wordpointer = buffer`, `bitindex = 0`, `ultmp = uctmp = 0`
    /// (паттерн `parse.c`: `fr->wordpointer = fr->bsbuf; fr->bitindex = 0`).
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self {
            buffer,
            wordpointer_offset: 0,
            bitindex: 0,
            ultmp: 0,
            uctmp: 0,
        }
    }

    /// Явная позиция (паттерн `parse.c`: `wordpointer = bsbuf + ssize -
    /// backstep; bitindex = 0`).
    pub fn with_position(
        buffer: &'a mut [u8],
        wordpointer_offset: isize,
        bitindex: i32,
    ) -> Self {
        Self {
            buffer,
            wordpointer_offset,
            bitindex,
            ultmp: 0,
            uctmp: 0,
        }
    }

    /// Индекс `wordpointer` в буфере (аналог вычитания указателей в C).
    pub fn wordpointer_index(&self) -> isize {
        self.wordpointer_offset
    }

    /// Установить `wordpointer` по индексу (аналог присваивания
    /// `fr->wordpointer = fr->bsbuf + k`).
    pub fn set_wordpointer_index(&mut self, offset: isize) {
        self.wordpointer_offset = offset;
    }

    /// Остаток буфера от `wordpointer` (C: сам указатель `wordpointer`).
    ///
    /// # Panics
    /// Если `wordpointer_offset` вне `0..=buffer.len()` — как срез в Rust
    /// (в C доступ вне объекта был бы UB).
    pub fn wordpointer(&self) -> &[u8] {
        &self.buffer[self.wordpointer_index_usize()..]
    }

    /// Мутабельный остаток от `wordpointer` (C-вызовы вида
    /// `fr->wordpointer[0] = ...; memset(fr->wordpointer + 2, ...)`).
    ///
    /// # Panics
    /// Как [`Self::wordpointer`].
    pub fn wordpointer_mut(&mut self) -> &mut [u8] {
        let idx = self.wordpointer_index_usize();
        &mut self.buffer[idx..]
    }

    fn wordpointer_index_usize(&self) -> usize {
        usize::try_from(self.wordpointer_offset)
            .expect("getbits: wordpointer before buffer start")
    }

    fn advance_wordpointer(&mut self, delta: i32) {
        // C: `fr->wordpointer += (fr->bitindex >> 3)` — арифметический
        // сдвиг, при отрицательном bitindex указатель идёт назад.
        self.wordpointer_offset += delta as isize;
    }

    // --- методы: та же семантика, что свободные функции ниже ---

    /// C: `backbits(fr, nob)`:
    /// `bitindex -= nob; wordpointer += bitindex >> 3; bitindex &= 0x7`.
    /// Пре-кондишн: `nob >= 0`, откат не выходит за начало буфера.
    pub fn backbits(&mut self, nob: i32) {
        self.bitindex -= nob;
        let adv = self.bitindex >> 3;
        self.advance_wordpointer(adv);
        self.bitindex &= 0x7;
    }

    /// C: `getbitoffset(fr)` = `((-bitindex) & 0x7)`.
    pub fn getbitoffset(&self) -> i32 {
        self.bitindex.wrapping_neg() & 0x7
    }

    /// C: `getbyte(fr)` = `(*wordpointer++)`.
    ///
    /// # Panics
    /// При чтении за концом буфера (в C — UB).
    pub fn getbyte(&mut self) -> Byte {
        let byte = self.wordpointer()[0];
        self.advance_wordpointer(1);
        byte
    }

    /// C: `skipbits(fr, nob)` — пропускает `nob` бит, результат
    /// (пропущенное значение, обрезанное по ходу в 24 бита) оставляет
    /// в `ultmp` и возвращает его, как макрос-выражение C.
    /// Пре-кондишн: `0 <= nob <= 24`, `bitindex` в `0..=7`, от
    /// `wordpointer` доступно минимум 3 байта.
    pub fn skipbits(&mut self, nob: i32) -> Ulong {
        let wp = self.wordpointer();
        let (b0, b1, b2) = (wp[0], wp[1], wp[2]);
        let mut ultmp = b0 as Ulong;
        ultmp = ultmp.wrapping_shl(8);
        ultmp |= b1 as Ulong;
        ultmp = ultmp.wrapping_shl(8);
        ultmp |= b2 as Ulong;
        ultmp = ultmp.wrapping_shl(self.bitindex as u32);
        ultmp &= 0xffffff;
        self.bitindex += nob;
        self.ultmp = ultmp.wrapping_shr((24 - nob) as u32);
        let adv = self.bitindex >> 3;
        self.advance_wordpointer(adv);
        self.bitindex &= 7;
        self.ultmp
    }

    /// C: `getbits_fast(fr, nob)` — быстрый путь для малых `nob`
    /// (в вызывающих `layer3.c` — до 8): первый байт обрезан к `byte`,
    /// второй байт подмешан сдвигом на 8.
    /// Пре-кондишн: `nob >= 0`, `bitindex` в `0..=7`, от `wordpointer`
    /// доступно минимум 2 байта.
    pub fn getbits_fast(&mut self, nob: i32) -> Ulong {
        let wp = self.wordpointer();
        let (b0, b1) = (wp[0], wp[1]);
        let bitindex = self.bitindex;
        // C: ultmp = (byte)(wordpointer[0] << bitindex) — int-сдвиг,
        // затем усечение к byte.
        let mut ultmp = ((b0 as u32).wrapping_shl(bitindex as u32) as Byte) as Ulong;
        ultmp |= (b1 as Ulong).wrapping_shl(bitindex as u32) >> 8;
        ultmp = ultmp.wrapping_shl(nob as u32);
        ultmp >>= 8;
        self.ultmp = ultmp;
        self.bitindex += nob;
        let adv = self.bitindex >> 3;
        self.advance_wordpointer(adv);
        self.bitindex &= 7;
        self.ultmp
    }

    /// C: `get1bit(fr)` — один бит: `uctmp = *wordpointer << bitindex`
    /// (с усечением к `byte`), `bitindex++`, возврат `uctmp >> 7`
    /// (в C это `int` 0/1; здесь `Byte` 0/1).
    /// Пре-кондишн: `bitindex` в `0..=7`, от `wordpointer` — 1 байт.
    pub fn get1bit(&mut self) -> Byte {
        let b0 = self.wordpointer()[0];
        // C: промоушн в int, сдвиг, усечение при присваивании в byte.
        self.uctmp = (b0 as u32).wrapping_shl(self.bitindex as u32) as Byte;
        self.bitindex += 1;
        let adv = self.bitindex >> 3;
        self.advance_wordpointer(adv);
        self.bitindex &= 7;
        self.uctmp >> 7
    }

    /// C: `getbits(fr, number_of_bits)` — `number_of_bits` бит из потока.
    /// Работает через локальный `rval` (`ultmp` не трогает), читает
    /// 3 байта lookahead, результат обрезан маской `0xffffff` и сдвинут
    /// на `24 - number_of_bits`.
    /// Пре-кондишн: `0 <= number_of_bits <= 24`, `bitindex` в `0..=7`,
    /// от `wordpointer` доступно минимум 3 байта.
    pub fn getbits(&mut self, number_of_bits: i32) -> Uint {
        let wp = self.wordpointer();
        let (b0, b1, b2) = (wp[0], wp[1], wp[2]);
        let mut rval = b0 as Ulong;
        rval = rval.wrapping_shl(8);
        rval |= b1 as Ulong;
        rval = rval.wrapping_shl(8);
        rval |= b2 as Ulong;
        rval = rval.wrapping_shl(self.bitindex as u32);
        rval &= 0xffffff;
        self.bitindex += number_of_bits;
        rval = rval.wrapping_shr((24 - number_of_bits) as u32);
        let adv = self.bitindex >> 3;
        self.advance_wordpointer(adv);
        self.bitindex &= 7;
        rval as Uint
    }

    /// C: `REFRESH_MASK` при локальных переменных вызывающего
    /// (`layer3.c`): добивает `mask` байтами из потока, пока
    /// `num < BITSHIFT`, за каждый байт `num += 8`, `part2remain -= 8`
    /// (безусловно, может уйти в минус). См. свободную [`refresh_mask`].
    pub fn refresh_mask(
        &mut self,
        mask: &mut Ulong,
        num: &mut i32,
        part2remain: &mut i32,
    ) {
        refresh_mask(self, mask, num, part2remain);
    }
}

// ---------------------------------------------------------------------------
// Свободные функции: прямые аналоги C-макросов/функции
// ---------------------------------------------------------------------------

/// C: `backbits(fr, nob)` (см. [`GetbitsFrame::backbits`]).
pub fn backbits(fr: &mut GetbitsFrame<'_>, nob: i32) {
    fr.backbits(nob);
}

/// C: `getbitoffset(fr)` (см. [`GetbitsFrame::getbitoffset`]).
pub fn getbitoffset(fr: &GetbitsFrame<'_>) -> i32 {
    fr.getbitoffset()
}

/// C: `getbyte(fr)` (см. [`GetbitsFrame::getbyte`]).
pub fn getbyte(fr: &mut GetbitsFrame<'_>) -> Byte {
    fr.getbyte()
}

/// C: `skipbits(fr, nob)` (см. [`GetbitsFrame::skipbits`]).
pub fn skipbits(fr: &mut GetbitsFrame<'_>, nob: i32) -> Ulong {
    fr.skipbits(nob)
}

/// C: `getbits_fast(fr, nob)` (см. [`GetbitsFrame::getbits_fast`]).
pub fn getbits_fast(fr: &mut GetbitsFrame<'_>, nob: i32) -> Ulong {
    fr.getbits_fast(nob)
}

/// C: `get1bit(fr)` (см. [`GetbitsFrame::get1bit`]).
pub fn get1bit(fr: &mut GetbitsFrame<'_>) -> Byte {
    fr.get1bit()
}

/// C: `getbits(fr, number_of_bits)` (см. [`GetbitsFrame::getbits`]).
pub fn getbits(fr: &mut GetbitsFrame<'_>, number_of_bits: i32) -> Uint {
    fr.getbits(number_of_bits)
}

/// C: `REFRESH_MASK`:
/// `while (num < BITSHIFT) { mask |= ((ulong)getbyte(fr)) << (BITSHIFT - num);
/// num += 8; part2remain -= 8; }`
///
/// `num`, `mask`, `part2remain` — локали вызывающего (`layer3.c`:
/// `int num`, `long mask`, `int part2remain`); здесь работаем с битовым
/// образом `mask` как `ulong` — для `long`-варианта см. [`refresh_mask_long`].
/// Байты берутся через [`getbyte`] безусловно: вызывающий обязан
/// гарантировать padding в буфере, как в C (чтение может выйти за
/// `part2remain` полезных бит).
pub fn refresh_mask(
    fr: &mut GetbitsFrame<'_>,
    mask: &mut Ulong,
    num: &mut i32,
    part2remain: &mut i32,
) {
    while *num < BITSHIFT as i32 {
        let byte = getbyte(fr) as Ulong;
        *mask |= byte.wrapping_shl((BITSHIFT as i32 - *num) as u32);
        *num += 8;
        *part2remain -= 8;
    }
}

/// C: `REFRESH_MASK` с `layer3.c`-типом `long mask`: та же побитовая
/// работа, что [`refresh_mask`], результат интерпретируется как
/// `long` (конверсии `as` сохраняют битовый образ при равной ширине).
pub fn refresh_mask_long(
    fr: &mut GetbitsFrame<'_>,
    mask: &mut Long,
    num: &mut i32,
    part2remain: &mut i32,
) {
    let mut bits = *mask as Ulong;
    refresh_mask(fr, &mut bits, num, part2remain);
    *mask = bits as Long;
}
