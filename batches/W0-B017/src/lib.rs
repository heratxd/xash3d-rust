//! Порт `engine/common/random.c` (Xash3D, Uncle Mike) — генератор ran1
//! из Numerical Recipes (Schrage, без переполнения 32-битного `int`).
//!
//! Точность: для одного и того же сида последовательность `lran1` /
//! `fran1` / `Com_Random*` байт-в-байт совпадает с C-оригиналом
//! (проверено компиляцией исходного `random.c`). Промежуточные
//! целочисленные операции — `i32` с `wrapping_*`: в C для патологических
//! входных данных (`INT_MIN` и т.п.) поведение — UB переполнения
//! знакового `int`, здесь оно определено как wrap по модулю 2^32.
//!
//! Состояние: в C это статики `idum` / `iy` / `iv[32]` (процесс-глобал,
//! без синхронизации). Здесь — [`Rng`] (состояние — значение, удобно
//! тестировать) плюс `thread_local`-обёртки с C-именами
//! ([`COM_SetRandomSeed`], [`lran1`], [`fran1`], [`Com_RandomFloat`],
//! [`Com_RandomLong`]), зеркалящие C-API. Различие с C: состояние не
//! общее на процесс, а per-thread (см. SUMMARY.md).

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

/// `MAX_RANDOM_RANGE` в C (`0x7FFFFFFFUL`).
pub const MAX_RANDOM_RANGE: u32 = 0x7FFF_FFFF;
/// `IA` — множитель LCG (16807 = 7^5).
pub const IA: i32 = 16807;
/// `IM` — модуль, 2^31 - 1 (простое число Мерсенна).
pub const IM: i32 = 2147483647;
/// `IQ` — `IM / IA`.
pub const IQ: i32 = 127773;
/// `IR` — `IM % IA`.
pub const IR: i32 = 2836;
/// `NTAB` — размер таблицы shuffling.
pub const NTAB: usize = 32;
/// `NDIV` — `1 + (IM - 1) / NTAB` = 67108864.
pub const NDIV: i32 = 1 + (IM - 1) / NTAB as i32;
/// `AM` — `1.0 / IM` (в C `double`).
pub const AM: f64 = 1.0 / IM as f64;
/// `EPS`.
pub const EPS: f64 = 1.2e-7;
/// `RNMX` — `1.0 - EPS` (в C `double`); `fran1` клампится к нему.
pub const RNMX: f64 = 1.0 - EPS;

/// `(float)AM` в C: `1.0/2147483647` округляется в `f32` ровно в `2^-31`.
const AM_F32: f32 = AM as f32;

/// Генератор ran1 с состоянием как у статиков в C:
/// `idum` (текущий сид/состояние LCG), `iy` (последний выданный),
/// `iv[NTAB]` (таблица перемешивания Bays–Durham).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    idum: i32,
    iy: i32,
    iv: [i32; NTAB],
}

impl Default for Rng {
    /// Как статические данные C при старте: всё по нулям.
    fn default() -> Self {
        Self {
            idum: 0,
            iy: 0,
            iv: [0; NTAB],
        }
    }
}

impl Rng {
    /// Пустой генератор (аналог состояния C до первого вызова).
    pub fn new() -> Self {
        Self::default()
    }

    /// Генератор сразу с сидом — `new()` + [`Rng::set_random_seed`].
    /// Для `seed == 0` сид берётся от времени (недетерминированно), как в C.
    pub fn with_seed(seed: i32) -> Self {
        let mut rng = Self::new();
        rng.set_random_seed(seed);
        rng
    }

    /// Текущий `idum` (для отладки/тестов; в C — файловая статика).
    pub fn idum(&self) -> i32 {
        self.idum
    }

    /// Последний выданный `iy`.
    pub fn iy(&self) -> i32 {
        self.iy
    }

    /// `COM_SetRandomSeed` из C.
    ///
    /// Если `l_seed == 0`, сид — `-time(NULL)` (секунды unix-эпохи,
    /// усечённые до `i32`, как присваивание `time_t` в `int` в C).
    /// Дальше, как в оригинале:
    /// `idum > 1000` → `-idum`; иначе `idum > -1000` → `idum - 22261048`.
    /// Внимание: `iy`/`iv` НЕ сбрасываются (зеркалит C); переинициализация
    /// таблицы произойдёт в `lran1`, поскольку после этого `idum <= 0`.
    pub fn set_random_seed(&mut self, l_seed: i32) {
        if l_seed != 0 {
            self.idum = l_seed;
        } else {
            // C: idum = -time(NULL); time_t — 64-битный, в int попадает
            // младшая половина. wrapping_neg + `as i32` дают те же биты.
            let secs: i64 = match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(d) => d.as_secs() as i64,
                Err(e) => -(e.duration().as_secs() as i64),
            };
            self.idum = secs.wrapping_neg() as i32;
        }

        if self.idum > 1000 {
            self.idum = self.idum.wrapping_neg();
        } else if self.idum > -1000 {
            self.idum = self.idum.wrapping_sub(22261048);
        }
    }

    /// `lran1`: следующее целое в `[1, IM)` (фактически `[0, 2147483646]`,
    /// на практике всегда `>= 1` после инициализации таблицы).
    pub fn lran1(&mut self) -> i32 {
        if self.idum <= 0 || self.iy == 0 {
            // C: if (-(idum) < 1) idum = 1; else idum = -(idum);
            // wrapping_neg(INT_MIN) == INT_MIN < 1 → idum = 1 (в C тут UB).
            if self.idum.wrapping_neg() < 1 {
                self.idum = 1;
            } else {
                self.idum = self.idum.wrapping_neg();
            }

            // NTAB + 7 ..= 0: первые 8 шагов (j = 39..32) "прогревают"
            // LCG и отбрасываются, остальные заполняют iv.
            for j in (0..=(NTAB + 7)).rev() {
                let k = self.idum / IQ;
                self.idum = IA.wrapping_mul(self.idum.wrapping_sub(k.wrapping_mul(IQ)))
                    .wrapping_sub(IR.wrapping_mul(k));
                if self.idum < 0 {
                    self.idum = self.idum.wrapping_add(IM);
                }
                if j < NTAB {
                    self.iv[j] = self.idum;
                }
            }
            self.iy = self.iv[0];
        }

        let k = self.idum / IQ;
        self.idum = IA.wrapping_mul(self.idum.wrapping_sub(k.wrapping_mul(IQ)))
            .wrapping_sub(IR.wrapping_mul(k));
        if self.idum < 0 {
            self.idum = self.idum.wrapping_add(IM);
        }
        let j = (self.iy / NDIV) as usize;
        self.iy = self.iv[j];
        self.iv[j] = self.idum;

        self.iy
    }

    /// `fran1`: float в `[0, 1)`, кламп к `(float)RNMX` сверху, как в C.
    pub fn fran1(&mut self) -> f32 {
        let temp = AM_F32 * self.lran1() as f32;
        // В C сравнение идёт в double: float temp промоутится в double,
        // RNMX — double-константа. Возврат — (float)RNMX.
        if (temp as f64) > RNMX {
            return RNMX as f32;
        }
        temp
    }

    /// `Com_RandomFloat`: float в `[fl_low, fl_high)`.
    /// Если генератор ещё не сидирован (`idum == 0`), сидируется от времени.
    pub fn com_random_float(&mut self, fl_low: f32, fl_high: f32) -> f32 {
        if self.idum == 0 {
            self.set_random_seed(0);
        }
        let fl = self.fran1();
        fl * (fl_high - fl_low) + fl_low
    }

    /// `Com_RandomLong`: безbias-ный (rejection sampling) int в `[l_low, l_high]`.
    ///
    /// Граничные случаи как в C: при пустом/слишком широком диапазоне
    /// (`x == 0` или `x - 1 > MAX_RANDOM_RANGE`, где `x = high - low + 1`
    /// считается в `u32` wrap) возвращает `l_low`, НЕ потребляя случайное
    /// число. `x = high - low + 1` в C — знаковое переполнение при
    /// `low = INT_MIN, high = INT_MAX` (UB); здесь wrap даёт `x == 0`.
    pub fn com_random_long(&mut self, l_low: i32, l_high: i32) -> i32 {
        if self.idum == 0 {
            self.set_random_seed(0);
        }

        let x: u32 = l_high.wrapping_sub(l_low).wrapping_add(1) as u32;
        if x == 0 || MAX_RANDOM_RANGE < x.wrapping_sub(1) {
            return l_low;
        }

        let max_acceptable = MAX_RANDOM_RANGE - ((MAX_RANDOM_RANGE + 1) % x);
        loop {
            let n = self.lran1() as u32;
            if n <= max_acceptable {
                return l_low.wrapping_add((n % x) as i32);
            }
        }
    }
}

thread_local! {
    /// Per-thread аналог процесс-глобалок C (`idum`/`iy`/`iv`).
    static GLOBAL_RNG: RefCell<Rng> = RefCell::new(Rng::new());
}

fn with_global<R>(f: impl FnOnce(&mut Rng) -> R) -> R {
    GLOBAL_RNG.with(|rng| f(&mut rng.borrow_mut()))
}

/// Глобалка: `COM_SetRandomSeed` (per-thread состояние, см. [`Rng`]).
#[allow(non_snake_case)]
pub fn COM_SetRandomSeed(l_seed: i32) {
    with_global(|rng| rng.set_random_seed(l_seed));
}

/// Глобалка: `lran1`.
#[allow(non_snake_case)]
pub fn lran1() -> i32 {
    with_global(|rng| rng.lran1())
}

/// Глобалка: `fran1`.
#[allow(non_snake_case)]
pub fn fran1() -> f32 {
    with_global(|rng| rng.fran1())
}

/// Глобалка: `Com_RandomFloat`.
#[allow(non_snake_case)]
pub fn Com_RandomFloat(fl_low: f32, fl_high: f32) -> f32 {
    with_global(|rng| rng.com_random_float(fl_low, fl_high))
}

/// Глобалка: `Com_RandomLong`.
#[allow(non_snake_case)]
pub fn Com_RandomLong(l_low: i32, l_high: i32) -> i32 {
    with_global(|rng| rng.com_random_long(l_low, l_high))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ожидаемые значения трейсятся из C-оригинала (скомпилирован и прогнан),
    // не из этой Rust-реализации.

    #[test]
    fn seed42_first10_lran1() {
        let mut rng = Rng::with_seed(42);
        let got: Vec<i32> = (0..10).map(|_| rng.lran1()).collect();
        assert_eq!(
            got,
            [
                64585434, 732410444, 246067704, 2052083884, 353682266, 535251679, 1431675923,
                218932994, 1637911690, 390917645
            ]
        );
    }

    #[test]
    fn seed1_first10_lran1() {
        let mut rng = Rng::with_seed(1);
        let got: Vec<i32> = (0..10).map(|_| rng.lran1()).collect();
        assert_eq!(
            got,
            [
                1672652053, 1932183681, 582342211, 826235900, 1619043826, 217488678, 1919329201,
                315043952, 1148667212, 1564523631
            ]
        );
    }

    #[test]
    fn default_raw_first10_lran1() {
        // Без сида: статическое состояние C (idum=0, iy=0) → ветка
        // инициализации кладёт idum=1, таблица строится от него.
        let mut rng = Rng::new();
        let got: Vec<i32> = (0..10).map(|_| rng.lran1()).collect();
        assert_eq!(
            got,
            [
                893351816, 197493099, 1624379149, 1137522503, 1998097157, 823564440, 1404280278,
                143542612, 1551901393, 1441282327
            ]
        );
    }

    #[test]
    fn seed_transform_idum_after_set() {
        // Ветки COM_SetRandomSeed: >1000 → минус; (-1000, 1000] → -22261048.
        let cases = [
            (1, -22261047),
            (42, -22261006),
            (1000, -22260048),
            (1001, -1001),
            (-1000, -1000),
            (-1001, -1001),
            (12345, -12345),
            (-999, -22262047),
            (22261048, -22261048),
        ];
        for (seed, expect_idum) in cases {
            assert_eq!(Rng::with_seed(seed).idum(), expect_idum, "seed={seed}");
        }
    }

    #[test]
    fn edge_seeds_sequences() {
        // Граничные сиды вокруг ±1000, трейс из C.
        let cases: [(i32, [i32; 5]); 4] = [
            (
                1000,
                [1399025413, 892473959, 1895321878, 803628169, 969227657],
            ),
            (
                1001,
                [1515875200, 614018158, 496393680, 1536409998, 1144257671],
            ),
            (
                -1000,
                [409298453, 997535591, 1994534678, 1078203199, 937365290],
            ),
            (
                12345,
                [1982386332, 715426902, 424962143, 2038867620, 1683198519],
            ),
        ];
        for (seed, expect) in cases {
            let mut rng = Rng::with_seed(seed);
            let got: [i32; 5] = std::array::from_fn(|_| rng.lran1());
            assert_eq!(got, expect, "seed={seed}");
        }
        // 1001 и -1001 после трансформации дают один и тот же idum → одну серию.
        let mut a = Rng::with_seed(1001);
        let mut b = Rng::with_seed(-1001);
        for _ in 0..10 {
            assert_eq!(a.lran1(), b.lran1());
        }
    }

    #[test]
    fn reseed_repeats_sequence() {
        let mut rng = Rng::with_seed(42);
        let first: Vec<i32> = (0..3).map(|_| rng.lran1()).collect();
        rng.set_random_seed(42);
        let second: Vec<i32> = (0..3).map(|_| rng.lran1()).collect();
        assert_eq!(first, second);

        rng.set_random_seed(7);
        let seven: Vec<i32> = (0..3).map(|_| rng.lran1()).collect();
        assert_eq!(seven, [1214368708, 1089930004, 2055211289]);
    }

    #[test]
    fn fran1_seed42_exact_bits() {
        let mut rng = Rng::with_seed(42);
        let got: Vec<u32> = (0..5).map(|_| rng.fran1().to_bits()).collect();
        assert_eq!(
            got,
            [0x3cf65fb6, 0x3eae9ec9, 0x3deaab20, 0x3f74a0a1, 0x3e28a61b]
        );
    }

    #[test]
    fn fran1_stays_in_unit_interval() {
        let mut rng = Rng::with_seed(12345);
        for _ in 0..10000 {
            let v = rng.fran1();
            assert!((0.0..1.0).contains(&v), "fran1 out of range: {v}");
        }
    }

    #[test]
    fn com_random_float_exact() {
        let mut rng = Rng::with_seed(42);
        let unit: Vec<u32> = (0..5)
            .map(|_| rng.com_random_float(0.0, 1.0).to_bits())
            .collect();
        assert_eq!(
            unit,
            [0x3cf65fb6, 0x3eae9ec9, 0x3deaab20, 0x3f74a0a1, 0x3e28a61b]
        );

        let mut rng = Rng::with_seed(42);
        let got: Vec<u32> = (0..5)
            .map(|_| rng.com_random_float(-2.0, 3.0).to_bits())
            .collect();
        assert_eq!(
            got,
            [0xbfecc086, 0xbe96e614, 0xbfb6aa86, 0x4031c8ca, 0xbf96982f]
        );
    }

    #[test]
    fn com_random_long_exact() {
        let cases: [(i32, i32, [i32; 10]); 3] = [
            (0, 100, [75, 56, 91, 22, 62, 58, 14, 41, 43, 74]),
            (
                1,
                65535,
                [33460, 56820, 49315, 51965, 55407, 27335, 63849, 46095, 60971, 1371],
            ),
            (-50, 50, [25, 6, 41, -28, 12, 8, -36, -9, -7, 24]),
        ];
        for (low, high, expect) in cases {
            let mut rng = Rng::with_seed(42);
            let got: [i32; 10] = std::array::from_fn(|_| rng.com_random_long(low, high));
            assert_eq!(got, expect, "range {low}..={high}");
        }
    }

    #[test]
    fn com_random_long_degenerate_and_full_range() {
        // x == 1: всегда low (число потребляется в C — цикл do..while).
        let mut rng = Rng::with_seed(42);
        assert_eq!(rng.com_random_long(5, 5), 5);
        assert_eq!(rng.com_random_long(5, 5), 5);

        // Полный [0, MAX_RANDOM_RANGE]: x = 2^31, maxAcceptable не режет,
        // результат(n % x) == lran1 — серии совпадают с прямым lran1.
        let mut rng = Rng::with_seed(42);
        let got: Vec<i32> = (0..10).map(|_| rng.com_random_long(0, i32::MAX)).collect();
        assert_eq!(
            got,
            [
                64585434, 732410444, 246067704, 2052083884, 353682266, 535251679, 1431675923,
                218932994, 1637911690, 390917645
            ]
        );
    }

    #[test]
    fn com_random_long_invalid_range_returns_low_without_consuming() {
        // В C x == 0 (high < low как wrap) → return lLow до lran1.
        let mut rng = Rng::with_seed(42);
        assert_eq!(rng.com_random_long(10, 0), 10);
        assert_eq!(rng.com_random_long(0, -1), 0);
        assert_eq!(rng.com_random_long(i32::MIN, i32::MAX), i32::MIN);
        // Ни одно значение не потреблено: следующее — первое для сида 42.
        assert_eq!(rng.lran1(), 64585434);
    }

    #[test]
    fn com_random_long_stays_in_range() {
        let mut rng = Rng::with_seed(999);
        for _ in 0..10000 {
            let v = rng.com_random_long(-7, 13);
            assert!((-7..=13).contains(&v), "out of range: {v}");
        }
    }

    #[test]
    fn seed_zero_seeds_from_time_but_nonzero() {
        // Недетерминированно по значению, детерминированно по свойству:
        // после COM_SetRandomSeed(0) idum != 0 для любого time_t.
        let mut rng = Rng::new();
        rng.set_random_seed(0);
        assert_ne!(rng.idum(), 0);
        let v = rng.lran1();
        assert!((1..IM).contains(&v), "lran1 out of range: {v}");

        // Com_Random* на насидированном генераторе сидируются сами (idum==0).
        let mut rng = Rng::new();
        let f = rng.com_random_float(0.0, 1.0);
        assert!((0.0..1.0).contains(&f));
        let mut rng = Rng::new();
        let n = rng.com_random_long(0, 100);
        assert!((0..=100).contains(&n));
    }

    #[test]
    fn thread_local_wrappers_match_struct() {
        COM_SetRandomSeed(42);
        assert_eq!([lran1(), lran1(), lran1()], [64585434, 732410444, 246067704]);

        COM_SetRandomSeed(42);
        assert_eq!(Com_RandomLong(0, 100), 75);
        assert_eq!(Com_RandomLong(0, 100), 56);

        COM_SetRandomSeed(42);
        assert_eq!(fran1().to_bits(), 0x3cf65fb6);
        assert_eq!(Com_RandomFloat(0.0, 1.0).to_bits(), 0x3eae9ec9);
    }
}
