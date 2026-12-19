//! `index.c` / `index.h` — компактная версия mpg123 (Uncle Mike, GPL-3.0-or-later).
//!
//! Frame index / seek table: разрежённая таблица «номер кадра -> байтовый
//! offset в потоке». Заполняется вызывающим кодом (в C — `parse.c` при
//! `FI_NEXT(index, fr->num)`), читается поиском по кадру (в C —
//! `frame_index_find` в `frame.c`, не входит в эту пару).
//!
//! Портировано 1:1: 6 публичных функций, 2 static-хелпера, макрос
//! `FI_NEXT`, структура `frame_index_t`. Поведение и порядок операций
//! (включая shrink side-effects перед `realloc`) сохранены.

/// `mpg_off_t` из `mpg123.h:52` (`typedef long`).
///
/// DEDUP: локальный алиас на платформенный `c_long` (Linux x86_64 = `i64`,
/// Windows = `i32`, как C `long`). При дедупликации заменить каноническим
/// типом mpg123-батча.
pub type MpgOffT = std::ffi::c_long;

/// Локальный byte source для seek-потребителей таблицы (DEDUP).
///
/// В `index.c` IO нет совсем: seek в байтовый offset выполняется не здесь,
/// а `frame_index_find`/`reader.c` вызывающего батча через reader handle.
/// Этот trait — локальная замена `r_lseek`/`r_read` для helper-методов
/// ниже; при дедупликации должен совпасть с каноническим byte-source
/// trait-ом остальных libmpg-батчей.
pub trait ByteSource {
    /// Переход к байтовому offset (аналог `lseek(pos, SEEK_SET)`),
    /// возвращает новую позицию.
    fn seek_to(&mut self, pos: MpgOffT) -> MpgOffT;
    /// Текущая байтовая позиция.
    fn tell(&self) -> MpgOffT;
    /// Прочитать из текущей позиции, сдвинуть её (аналог `r_read`).
    /// Возвращает число прочитанных байт.
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let _ = buf;
        0
    }
}

/// In-memory [`ByteSource`] для тестов и PASS 1 wiring.
/// `seek_to` клампится в `[0, len]` (C `lseek` разрешил бы позицию за EOF,
/// для in-memory источника это не имеет смысла).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MemByteSource {
    pub bytes: Vec<u8>,
    pub pos: MpgOffT,
}

impl MemByteSource {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes, pos: 0 }
    }
}

impl ByteSource for MemByteSource {
    fn seek_to(&mut self, pos: MpgOffT) -> MpgOffT {
        let len = self.bytes.len() as MpgOffT;
        self.pos = pos.clamp(0, len);
        self.pos
    }

    fn tell(&self) -> MpgOffT {
        self.pos
    }

    fn read(&mut self, buf: &mut [u8]) -> usize {
        if self.pos < 0 {
            return 0;
        }
        let start = self.pos as usize;
        if start >= self.bytes.len() {
            return 0;
        }
        let n = buf.len().min(self.bytes.len() - start);
        buf[..n].copy_from_slice(&self.bytes[start..start + n]);
        self.pos += n as MpgOffT;
        n
    }
}

/// `frame_index_t` из `index.h`.
///
/// Инвариант (как в C, где поля публичны и вызывающий код их трогает):
/// `data.len() == size`, валидны записи `data[..fill]`, `fill <= size`.
/// Методы ниже инвариант поддерживают; ручная порча полей = UB-аналог в C.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameIndex {
    /// Actual data, the frame positions (в C: `mpg_off_t *data`).
    pub data: Vec<MpgOffT>,
    /// Advancement in frame number per index point.
    pub step: MpgOffT,
    /// Frame offset supposed to come next into the index.
    pub next: MpgOffT,
    /// Total number of possible entries.
    pub size: usize,
    /// Number of used entries.
    pub fill: usize,
    /// If > 0: index allowed to grow on need with these steps,
    /// instead of lowering resolution.
    pub grow_size: usize,
}

/// `FI_NEXT(fi, framenum)` из `index.h:30`:
/// `((fi).size && framenum == (fi).next)`.
#[macro_export]
macro_rules! FI_NEXT {
    ($fi:expr, $framenum:expr) => {
        $fi.size != 0 && $framenum == $fi.next
    };
}

// ---------------------------------------------------------------------------
// static helpers из index.c
// ---------------------------------------------------------------------------

/// `fi_next` (static): next expected frame offset, one step ahead.
fn fi_next(fi: &FrameIndex) -> MpgOffT {
    // C: (mpg_off_t)fill * step. wrapping — signed overflow там UB,
    // для реальных значений недостижимо.
    (fi.fill as MpgOffT).wrapping_mul(fi.step)
}

/// `fi_shrink` (static): shrink down the used index to the half.
fn fi_shrink(fi: &mut FrameIndex) {
    if fi.fill < 2 {
        return; // won't shrink below 1. (в C ранний return без обновления next)
    } else {
        // double the step, half the fill. Works as well for fill%2 = 1
        fi.step = fi.step.wrapping_mul(2);
        fi.fill /= 2;
        // move the data down.
        for c in 0..fi.fill {
            let v = fi.data[2 * c];
            fi.data[c] = v;
        }
    }
    fi.next = fi_next(fi);
}

impl FrameIndex {
    /// `fi_init`: zero/NULL everything, step = 1.
    pub fn new() -> Self {
        let mut fi = Self {
            data: Vec::new(),
            step: 1,
            fill: 0,
            size: 0,
            grow_size: 0,
            next: 0,
        };
        fi.next = fi_next(&fi);
        fi
    }

    /// `fi_init` — метод с именем C-функции.
    pub fn fi_init(&mut self) {
        *self = Self::new();
    }

    /// `fi_exit`: free data, then re-init (still prepared for further fun).
    pub fn fi_exit(&mut self) {
        if self.size != 0 && !self.data.is_empty() {
            self.data.clear();
            self.data.shrink_to_fit();
        }
        self.fi_init();
    }

    /// `fi_resize`: prepare a given size, preserving current fill if possible.
    /// Возвращает 0 при успехе, -1 при неудаче аллокации (как C `int`).
    pub fn fi_resize(&mut self, newsize: usize) -> i32 {
        if newsize == self.size {
            return 0;
        }

        if newsize > 0 && newsize < self.size {
            // when we reduce buffer size a bit, shrink stuff.
            // (цикл завершается: fill > newsize >= 1  =>  fill >= 2,
            //  значит fi_shrink не упирается в ранний return)
            while self.fill > newsize {
                fi_shrink(self);
            }
        }

        // realloc. При неудаче роста C оставляет старый блок и уже
        // выполненные shrink-изменения; try_reserve_exact ведёт себя так же.
        if newsize == 0 {
            self.data.clear();
            self.data.shrink_to_fit();
        } else if newsize > self.data.len() {
            if self
                .data
                .try_reserve_exact(newsize - self.data.len())
                .is_err()
            {
                return -1;
            }
            self.data.resize(newsize, 0);
        } else if newsize < self.data.len() {
            self.data.truncate(newsize);
        }
        self.size = newsize;

        if self.fill > self.size {
            self.fill = self.size;
        }
        self.next = fi_next(self);
        0
    }

    /// `fi_add`: append a frame position, reducing index density if needed.
    ///
    /// Как и в C, сам счётчик кадра сюда не передаётся: вызывающий код
    /// сначала проверяет [`FI_NEXT`] (или [`FrameIndex::is_next`]).
    pub fn fi_add(&mut self, pos: MpgOffT) {
        if self.fill == self.size {
            let framenum = (self.fill as MpgOffT).wrapping_mul(self.step);

            // index is full, we need to shrink... or grow.
            // store the current frame number to check later if we still want it.
            // if we want not / cannot grow, we shrink.
            let grown = self.grow_size != 0
                && self.fi_resize(self.size.wrapping_add(self.grow_size)) == 0;
            if !grown {
                fi_shrink(self);
            }

            // now check if we still want to add this frame
            // (could be that not, because of changed step).
            if self.next != framenum {
                return;
            }
        }

        // when we are here, we want that frame.
        if self.fill < self.size {
            // safeguard for size = 1, or just generally
            self.data[self.fill] = pos;
            self.fill += 1;
            self.next = fi_next(self);
        }
    }

    /// `fi_set`: replace the frame index.
    ///
    /// `offsets = None` — C `NULL`: allocation only, no entries yet
    /// (`fill` в поле становится 0, хотя size = запрошенный fill).
    /// `Some(offsets)` требует `offsets.len() >= fill` — precondition
    /// C `memcpy` (нарушение = паника вместо UB).
    pub fn fi_set(&mut self, offsets: Option<&[MpgOffT]>, step: MpgOffT, fill: usize) -> i32 {
        if self.fi_resize(fill) == -1 {
            return -1;
        }

        // NOTE: в C step ставится после resize с уже старым step/next.
        self.step = step;

        if let Some(offsets) = offsets {
            assert!(
                offsets.len() >= fill,
                "fi_set: offsets shorter than fill (C memcpy precondition)"
            );
            self.data[..fill].copy_from_slice(&offsets[..fill]);
            self.fill = fill;
        } else {
            // allocation only, no entries in index yet
            self.fill = 0;
        }

        self.next = fi_next(self);
        0
    }

    /// `fi_reset`: empty the index (fill=0, step=1), keep current size
    /// (и grow_size — в C он не трогается).
    pub fn fi_reset(&mut self) {
        self.fill = 0;
        self.step = 1;
        self.next = fi_next(self);
    }

    /// Условие `FI_NEXT(self, framenum)`.
    pub fn is_next(&self, framenum: MpgOffT) -> bool {
        self.size != 0 && framenum == self.next
    }

    // -----------------------------------------------------------------------
    // EXTRA helpers (нет в index.c; помечены отдельно от C API)
    // -----------------------------------------------------------------------

    /// Валидные записи индекса (`data[..fill]`).
    pub fn entries(&self) -> &[MpgOffT] {
        &self.data[..self.fill.min(self.data.len())]
    }

    /// Индексная часть `frame_index_find` (`frame.c`, соседний батч):
    /// ближайшая запись не позже `want_frame`. Возвращает
    /// `(index, frame_number, byte_pos)`.
    ///
    /// `None`, если индекс пуст или `step <= 0` (в C это пустой индекс /
    /// деление на ноль; здесь безопасный отказ). Отрицательный
    /// `want_frame` клампится к первой записи (в C cast в size_t дал бы
    /// последнюю запись — EXTRA helper, не порт `frame_index_find`).
    pub fn find_entry(&self, want_frame: MpgOffT) -> Option<(usize, MpgOffT, MpgOffT)> {
        if self.fill == 0 || self.step <= 0 {
            return None;
        }
        let q = want_frame / self.step;
        let idx = if q <= 0 {
            0
        } else if (q as u64) >= self.fill as u64 {
            self.fill - 1
        } else {
            q as usize
        };
        let byte_pos = *self.data.get(idx)?;
        Some((idx, (idx as MpgOffT).wrapping_mul(self.step), byte_pos))
    }

    /// Как [`FrameIndex::find_entry`], но пустой/непригодный индекс даёт
    /// `(0, 0)` — дефолт `frame_index_find` («file start, frame 0»).
    pub fn find(&self, want_frame: MpgOffT) -> (MpgOffT, MpgOffT) {
        match self.find_entry(want_frame) {
            Some((_, get_frame, byte_pos)) => (byte_pos, get_frame),
            None => (0, 0),
        }
    }

    /// EXTRA: найти позицию для `want_frame` и перевести `src` на неё
    /// через [`ByteSource`]. Возвращает `(byte_pos, get_frame)`.
    pub fn seek_source<S: ByteSource + ?Sized>(
        &self,
        src: &mut S,
        want_frame: MpgOffT,
    ) -> (MpgOffT, MpgOffT) {
        let (byte_pos, get_frame) = self.find(want_frame);
        src.seek_to(byte_pos);
        (byte_pos, get_frame)
    }
}

impl Default for FrameIndex {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Free-function wrappers с именами C-функций (1:1 сигнатуры index.h)
// ---------------------------------------------------------------------------

/// `fi_init(fi)` (C).
pub fn fi_init(fi: &mut FrameIndex) {
    fi.fi_init();
}

/// `fi_exit(fi)` (C).
pub fn fi_exit(fi: &mut FrameIndex) {
    fi.fi_exit();
}

/// `fi_resize(fi, newsize)` (C): 0 ok, -1 alloc fail.
pub fn fi_resize(fi: &mut FrameIndex, newsize: usize) -> i32 {
    fi.fi_resize(newsize)
}

/// `fi_add(fi, pos)` (C).
pub fn fi_add(fi: &mut FrameIndex, pos: MpgOffT) {
    fi.fi_add(pos);
}

/// `fi_set(fi, offsets, step, fill)` (C): 0 ok, -1 alloc fail.
pub fn fi_set(fi: &mut FrameIndex, offsets: Option<&[MpgOffT]>, step: MpgOffT, fill: usize) -> i32 {
    fi.fi_set(offsets, step, fill)
}

/// `fi_reset(fi)` (C).
pub fn fi_reset(fi: &mut FrameIndex) {
    fi.fi_reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Цикл вызывающего C-кода (parse.c): добавляем кадр, только если
    /// FI_NEXT(index, framenum). Возвращает (fill, step, next, entries).
    fn add_frames(fi: &mut FrameIndex, upto: MpgOffT) {
        for f in 0..=upto {
            if FI_NEXT!(fi, f) {
                fi.fi_add(100 + f * 10);
            }
        }
    }

    #[test]
    fn init_defaults() {
        let fi = FrameIndex::new();
        assert_eq!(fi.data, Vec::<MpgOffT>::new());
        assert_eq!((fi.step, fi.next, fi.size, fi.fill, fi.grow_size), (1, 0, 0, 0, 0));
        assert!(!fi.is_next(0)); // size == 0
        let mut fi2 = FrameIndex::default();
        fi_resize(&mut fi2, 4);
        assert_eq!((fi2.size, fi2.fill, fi2.next), (4, 0, 0));
        assert!(FI_NEXT!(fi2, 0));
    }

    #[test]
    fn add_shrinks_when_full() {
        let mut fi = FrameIndex::new();
        assert_eq!(fi.fi_resize(4), 0);
        add_frames(&mut fi, 4);
        // frames 0..3 при step=1, кадр 4 после shrink (step=2)
        assert_eq!((fi.fill, fi.step, fi.next), (3, 2, 6));
        assert_eq!(fi.entries(), &[100, 120, 140]);
        add_frames(&mut fi, 5); // кадр 5 пропущен вызывающим (next==6)
        assert_eq!(fi.fill, 3);
        // вторая волна через свободные функции-обёртки
        if FI_NEXT!(fi, 6) {
            fi_add(&mut fi, 160);
        }
        assert_eq!((fi.fill, fi.next), (4, 8));
        assert_eq!(fi.entries(), &[100, 120, 140, 160]);
        // кадр 8: shrink до step=4, копируются чётные записи
        if FI_NEXT!(fi, 8) {
            fi.fi_add(180);
        }
        assert_eq!((fi.fill, fi.step, fi.next), (3, 4, 12));
        assert_eq!(fi.entries(), &[100, 140, 180]);
    }

    #[test]
    fn add_grows_instead_of_shrinking() {
        let mut fi = FrameIndex::new();
        fi.grow_size = 3;
        assert_eq!(fi.fi_resize(2), 0);
        for f in 0..3 {
            assert!(fi.is_next(f));
            fi.fi_add(10 + f);
        }
        // кадр 2 попал уже после grow 2 -> 5, step не менялся
        assert_eq!((fi.size, fi.fill, fi.step), (5, 3, 1));
        assert_eq!(fi.entries(), &[10, 11, 12]);
    }

    #[test]
    fn size_one_never_shrinks() {
        let mut fi = FrameIndex::new();
        assert_eq!(fi.fi_resize(1), 0);
        fi.fi_add(42);
        assert_eq!((fi.fill, fi.step, fi.next), (1, 1, 1));
        fi.fi_add(43); // shrink no-op, next==framenum, но fill==size: не влезает
        assert_eq!((fi.fill, fi.step), (1, 1));
        assert_eq!(fi.entries(), &[42]);
    }

    #[test]
    fn resize_shrinks_then_truncates() {
        let mut fi = FrameIndex::new();
        assert_eq!(fi.fi_resize(8), 0);
        add_frames(&mut fi, 4); // fill=5, step=1, entries 100,110,120,130,140
        assert_eq!((fi.fill, fi.step), (5, 1));
        assert_eq!(fi.fi_resize(2), 0);
        // while fill>2 shrink: step=2/fill=2 (5/2), entries чётные
        assert_eq!((fi.size, fi.fill, fi.step, fi.next), (2, 2, 2, 4));
        assert_eq!(fi.entries(), &[100, 120]);
        // resize в тот же размер — no-op 0
        assert_eq!(fi.fi_resize(2), 0);
        assert_eq!(fi.entries(), &[100, 120]);
        // resize(0): fill клампится к size=0
        assert_eq!(fi.fi_resize(0), 0);
        assert_eq!((fi.size, fi.fill, fi.next), (0, 0, 0));
        assert!(fi.data.is_empty());
    }

    #[test]
    fn resize_huge_fails_minus_one() {
        let mut fi = FrameIndex::new();
        assert_eq!(fi.fi_resize(4), 0);
        fi.fi_add(7);
        assert_eq!(fi.fi_resize(usize::MAX), -1);
        // realloc fail: size/data как были (shrink-фазы тут нет — рост)
        assert_eq!((fi.size, fi.fill, fi.step), (4, 1, 1));
        assert_eq!(fi.entries(), &[7]);
    }

    #[test]
    fn set_with_and_without_offsets() {
        let mut fi = FrameIndex::new();
        assert_eq!(fi.fi_resize(4), 0);
        fi.fi_add(1);
        fi.fi_add(2);
        // step ставится ПОСЛЕ resize (со старым step внутри resize)
        assert_eq!(fi_set(&mut fi, Some(&[7, 8]), 5, 2), 0);
        assert_eq!((fi.size, fi.fill, fi.step, fi.next), (2, 2, 5, 10));
        assert_eq!(fi.entries(), &[7, 8]);
        // NULL offsets: только аллокация, поле fill=0
        assert_eq!(fi.fi_set(None, 7, 3), 0);
        assert_eq!((fi.size, fi.fill, fi.step, fi.next), (3, 0, 7, 0));
        assert!(fi.entries().is_empty());
    }

    #[test]
    #[should_panic(expected = "offsets shorter than fill")]
    fn set_short_offsets_panics() {
        let mut fi = FrameIndex::new();
        let _ = fi.fi_set(Some(&[1]), 1, 2);
    }

    #[test]
    fn reset_keeps_size_and_grow_exit_zeroes() {
        let mut fi = FrameIndex::new();
        fi.grow_size = 9;
        assert_eq!(fi.fi_resize(4), 0);
        fi.fi_add(5);
        fi_reset(&mut fi);
        assert_eq!((fi.fill, fi.step, fi.next, fi.size, fi.grow_size), (0, 1, 0, 4, 9));
        fi_exit(&mut fi);
        assert_eq!(fi, FrameIndex::new());
        assert_eq!((fi.size, fi.grow_size), (0, 0));
    }

    #[test]
    fn find_and_seek_source() {
        let mut fi = FrameIndex::new();
        assert_eq!(fi.fi_set(Some(&[1000, 2000, 3000]), 10, 3), 0);
        assert_eq!(fi.find(0), (1000, 0));
        assert_eq!(fi.find(25), (3000, 20));
        assert_eq!(fi.find(10_000), (3000, 20)); // за концом — последняя запись
        assert_eq!(fi.find_entry(15), Some((1, 10, 2000)));
        let mut src = MemByteSource::new(vec![0u8; 4096]);
        assert_eq!(fi.seek_source(&mut src, 15), (2000, 10));
        assert_eq!(src.tell(), 2000);
        let mut buf = [0u8; 4];
        src.bytes[2000] = 0xAB;
        assert_eq!(src.read(&mut buf), 4);
        assert_eq!(buf[0], 0xAB);
        // пустой индекс -> (0,0), seek_to(0)
        let empty = FrameIndex::new();
        assert_eq!(empty.find(123), (0, 0));
        assert_eq!(empty.seek_source(&mut src, 123), (0, 0));
        assert_eq!(src.tell(), 0);
    }
}
