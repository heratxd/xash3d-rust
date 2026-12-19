//! Порт `xash3d/common/engine_features.h` — фичи движка, которые модмейкер
//! может включить через колбэк `SV_CheckFeatures`.
//!
//! В C это девять `#define` вида `(1<<n)` (n = 0..=8), а результат колбэка —
//! сырой `unsigned int` (`host.features`), который движок проверяет
//! операцией `&`. Здесь сохранены все три слоя:
//!
//! * standalone-`u32` константы с теми же именами и значениями, что в C;
//! * [`EngineFeature`] — один отдельный флаг (enum, дискриминанты = те же биты);
//! * [`EngineFeatures`] — обёртка над `u32` с операторами `| & ^ !` и методами
//!   `contains`/`insert`/`remove`, как принято для битфлагов без внешних крейтов.
//!
//! Неизвестные биты: C хранит их в `host.features` как есть (движок их просто
//! не проверяет). Поэтому [`EngineFeatures::from_bits`] сохраняет все биты,
//! а [`EngineFeatures::iter`] отдаёт только известные фичи.

use std::iter::FromIterator;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

// --- Сырые константы: имена и значения 1-в-1 как в engine_features.h ---

/// (1<<0) Заменять стандартное сообщение `WRITE_COORD` на большое —
/// поддержка мира шире 8192 единиц.
pub const ENGINE_WRITE_LARGE_COORD: u32 = 1 << 0;
/// (1<<1) Строить surface meshes, уходящие в `mextrasurf->mesh`.
/// Для модмейкеров и кастомных рендереров.
pub const ENGINE_BUILD_SURFMESHES: u32 = 1 << 1;
/// (1<<2) Загружать deluxemap для карты (если присутствует).
pub const ENGINE_LOAD_DELUXEDATA: u32 = 1 << 2;
/// (1<<3) Трансформировать bbox трейса в локальное пространство
/// вращающихся bmodels.
pub const ENGINE_TRANSFORM_TRACE_AABB: u32 = 1 << 3;
/// (1<<4) Лайтмапы 256x256 вместо стандартных 128x128.
pub const ENGINE_LARGE_LIGHTMAPS: u32 = 1 << 4;
/// (1<<5) Компенсировать баг Quake (инвертированный pitch) для модов,
/// где этот баг исправлен.
pub const ENGINE_COMPENSATE_QUAKE_BUG: u32 = 1 << 5;
/// (1<<6) Отключить поддержку HD-текстур: у кастомного рендерера свой путь загрузки.
pub const ENGINE_DISABLE_HDTEXTURES: u32 = 1 << 6;
/// (1<<7) Вернуть в движок лерпинг `MOVETYPE_STEP`.
pub const ENGINE_COMPUTE_STUDIO_LERP: u32 = 1 << 7;
/// (1<<8) Имитировать dedicated thread для главного цикла движка (перфоманс).
pub const ENGINE_THREADED_MAIN_LOOP: u32 = 1 << 8;

/// Все девять известных битов: `0b1_1111_1111` = 511.
pub const ENGINE_FEATURES_ALL: u32 = ENGINE_WRITE_LARGE_COORD
    | ENGINE_BUILD_SURFMESHES
    | ENGINE_LOAD_DELUXEDATA
    | ENGINE_TRANSFORM_TRACE_AABB
    | ENGINE_LARGE_LIGHTMAPS
    | ENGINE_COMPENSATE_QUAKE_BUG
    | ENGINE_DISABLE_HDTEXTURES
    | ENGINE_COMPUTE_STUDIO_LERP
    | ENGINE_THREADED_MAIN_LOOP;

/// Одна отдельная фича движка. Дискриминанты — те же биты, что в C.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EngineFeature {
    /// `ENGINE_WRITE_LARGE_COORD` (1<<0).
    WriteLargeCoord = ENGINE_WRITE_LARGE_COORD,
    /// `ENGINE_BUILD_SURFMESHES` (1<<1).
    BuildSurFMeshes = ENGINE_BUILD_SURFMESHES,
    /// `ENGINE_LOAD_DELUXEDATA` (1<<2).
    LoadDeluxeData = ENGINE_LOAD_DELUXEDATA,
    /// `ENGINE_TRANSFORM_TRACE_AABB` (1<<3).
    TransformTraceAabb = ENGINE_TRANSFORM_TRACE_AABB,
    /// `ENGINE_LARGE_LIGHTMAPS` (1<<4).
    LargeLightmaps = ENGINE_LARGE_LIGHTMAPS,
    /// `ENGINE_COMPENSATE_QUAKE_BUG` (1<<5).
    CompensateQuakeBug = ENGINE_COMPENSATE_QUAKE_BUG,
    /// `ENGINE_DISABLE_HDTEXTURES` (1<<6).
    DisableHdTextures = ENGINE_DISABLE_HDTEXTURES,
    /// `ENGINE_COMPUTE_STUDIO_LERP` (1<<7).
    ComputeStudioLerp = ENGINE_COMPUTE_STUDIO_LERP,
    /// `ENGINE_THREADED_MAIN_LOOP` (1<<8).
    ThreadedMainLoop = ENGINE_THREADED_MAIN_LOOP,
}

impl EngineFeature {
    /// Все фичи в порядке бит C (0..=8).
    pub const ALL: [Self; 9] = [
        Self::WriteLargeCoord,
        Self::BuildSurFMeshes,
        Self::LoadDeluxeData,
        Self::TransformTraceAabb,
        Self::LargeLightmaps,
        Self::CompensateQuakeBug,
        Self::DisableHdTextures,
        Self::ComputeStudioLerp,
        Self::ThreadedMainLoop,
    ];

    /// Бит этой фичи как `u32` (значение соответствующей C-константы).
    pub const fn bits(self) -> u32 {
        self as u32
    }

    /// Позиция бита: 0 для `WriteLargeCoord` … 8 для `ThreadedMainLoop`.
    pub const fn bit_index(self) -> u32 {
        match self {
            Self::WriteLargeCoord => 0,
            Self::BuildSurFMeshes => 1,
            Self::LoadDeluxeData => 2,
            Self::TransformTraceAabb => 3,
            Self::LargeLightmaps => 4,
            Self::CompensateQuakeBug => 5,
            Self::DisableHdTextures => 6,
            Self::ComputeStudioLerp => 7,
            Self::ThreadedMainLoop => 8,
        }
    }

    /// Фича ровно по одному биту; `None` для 0, комбинаций и неизвестных битов.
    pub const fn from_bits(bits: u32) -> Option<Self> {
        if bits == ENGINE_WRITE_LARGE_COORD {
            Some(Self::WriteLargeCoord)
        } else if bits == ENGINE_BUILD_SURFMESHES {
            Some(Self::BuildSurFMeshes)
        } else if bits == ENGINE_LOAD_DELUXEDATA {
            Some(Self::LoadDeluxeData)
        } else if bits == ENGINE_TRANSFORM_TRACE_AABB {
            Some(Self::TransformTraceAabb)
        } else if bits == ENGINE_LARGE_LIGHTMAPS {
            Some(Self::LargeLightmaps)
        } else if bits == ENGINE_COMPENSATE_QUAKE_BUG {
            Some(Self::CompensateQuakeBug)
        } else if bits == ENGINE_DISABLE_HDTEXTURES {
            Some(Self::DisableHdTextures)
        } else if bits == ENGINE_COMPUTE_STUDIO_LERP {
            Some(Self::ComputeStudioLerp)
        } else if bits == ENGINE_THREADED_MAIN_LOOP {
            Some(Self::ThreadedMainLoop)
        } else {
            None
        }
    }

    /// Имя C-константы, например `"ENGINE_WRITE_LARGE_COORD"`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::WriteLargeCoord => "ENGINE_WRITE_LARGE_COORD",
            Self::BuildSurFMeshes => "ENGINE_BUILD_SURFMESHES",
            Self::LoadDeluxeData => "ENGINE_LOAD_DELUXEDATA",
            Self::TransformTraceAabb => "ENGINE_TRANSFORM_TRACE_AABB",
            Self::LargeLightmaps => "ENGINE_LARGE_LIGHTMAPS",
            Self::CompensateQuakeBug => "ENGINE_COMPENSATE_QUAKE_BUG",
            Self::DisableHdTextures => "ENGINE_DISABLE_HDTEXTURES",
            Self::ComputeStudioLerp => "ENGINE_COMPUTE_STUDIO_LERP",
            Self::ThreadedMainLoop => "ENGINE_THREADED_MAIN_LOOP",
        }
    }

    /// Эта фича как флаг-маска [`EngineFeatures`].
    pub const fn flag(self) -> EngineFeatures {
        EngineFeatures(self.bits())
    }
}

/// Набор включённых фич движка — аналог сырого `unsigned int` `host.features`
/// в C плюс проверка через `&`. Неизвестные биты сохраняются (см. модуль).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct EngineFeatures(u32);

impl EngineFeatures {
    pub const ENGINE_WRITE_LARGE_COORD: Self = Self(ENGINE_WRITE_LARGE_COORD);
    pub const ENGINE_BUILD_SURFMESHES: Self = Self(ENGINE_BUILD_SURFMESHES);
    pub const ENGINE_LOAD_DELUXEDATA: Self = Self(ENGINE_LOAD_DELUXEDATA);
    pub const ENGINE_TRANSFORM_TRACE_AABB: Self = Self(ENGINE_TRANSFORM_TRACE_AABB);
    pub const ENGINE_LARGE_LIGHTMAPS: Self = Self(ENGINE_LARGE_LIGHTMAPS);
    pub const ENGINE_COMPENSATE_QUAKE_BUG: Self = Self(ENGINE_COMPENSATE_QUAKE_BUG);
    pub const ENGINE_DISABLE_HDTEXTURES: Self = Self(ENGINE_DISABLE_HDTEXTURES);
    pub const ENGINE_COMPUTE_STUDIO_LERP: Self = Self(ENGINE_COMPUTE_STUDIO_LERP);
    pub const ENGINE_THREADED_MAIN_LOOP: Self = Self(ENGINE_THREADED_MAIN_LOOP);

    /// Все известные фичи сразу (`ENGINE_FEATURES_ALL` = 511).
    pub const ALL: Self = Self(ENGINE_FEATURES_ALL);

    /// Пустой набор.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Обёртка над сырыми битами без проверки и без обрезки неизвестных —
    /// как присваивание результата `SV_CheckFeatures()` в `host.features`.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Сырые биты (значение, которое в C вернул бы колбэк).
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// True, если установлены все биты `other` (для пустого `other` — всегда true).
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// True, если пересечение с `other` не пусто (аналог `host.features & FLAG` в C).
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// True, если включена конкретная фича.
    pub const fn has_feature(self, feature: EngineFeature) -> bool {
        self.0 & feature.bits() != 0
    }

    /// Включить фичи `other`; возвращает true, если набор изменился.
    pub fn insert(&mut self, other: Self) -> bool {
        let changed = !self.contains(other);
        self.0 |= other.0;
        changed
    }

    /// Выключить фичи `other`; возвращает true, если набор изменился.
    pub fn remove(&mut self, other: Self) -> bool {
        let changed = self.intersects(other);
        self.0 &= !other.0;
        changed
    }

    /// Переключить фичи `other`; возвращает true, если набор изменился
    /// (изменяется всегда, кроме пустого `other`).
    pub fn toggle(&mut self, other: Self) -> bool {
        let changed = other.0 != 0;
        self.0 ^= other.0;
        changed
    }

    /// Итератор по включённым известным фичам в порядке бит C (0..=8).
    /// Неизвестные биты пропускаются.
    pub const fn iter(self) -> EngineFeatureIter {
        EngineFeatureIter {
            bits: self.0,
            next_bit: 0,
        }
    }
}

impl From<EngineFeature> for EngineFeatures {
    fn from(feature: EngineFeature) -> Self {
        feature.flag()
    }
}

impl From<EngineFeatures> for u32 {
    fn from(features: EngineFeatures) -> Self {
        features.bits()
    }
}

impl FromIterator<EngineFeature> for EngineFeatures {
    fn from_iter<T: IntoIterator<Item = EngineFeature>>(iter: T) -> Self {
        let mut features = Self::empty();
        for feature in iter {
            features.insert(feature.flag());
        }
        features
    }
}

impl BitOr for EngineFeatures {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for EngineFeatures {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for EngineFeatures {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for EngineFeatures {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for EngineFeatures {
    type Output = Self;
    fn bitxor(self, rhs: Self) -> Self {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for EngineFeatures {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

/// Как `~` над сырым `unsigned int` в C: инвертируются все 32 бита,
/// без маскирования по известным фичам.
impl Not for EngineFeatures {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0)
    }
}

/// Итератор по включённым фичам, см. [`EngineFeatures::iter`].
pub struct EngineFeatureIter {
    bits: u32,
    next_bit: u32,
}

impl Iterator for EngineFeatureIter {
    type Item = EngineFeature;

    fn next(&mut self) -> Option<Self::Item> {
        while self.next_bit < 9 {
            let index = self.next_bit;
            self.next_bit += 1;
            let feature = EngineFeature::ALL[index as usize];
            if self.bits & feature.bits() != 0 {
                return Some(feature);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_constants_exact_values() {
        assert_eq!(ENGINE_WRITE_LARGE_COORD, 1 << 0);
        assert_eq!(ENGINE_BUILD_SURFMESHES, 1 << 1);
        assert_eq!(ENGINE_LOAD_DELUXEDATA, 1 << 2);
        assert_eq!(ENGINE_TRANSFORM_TRACE_AABB, 1 << 3);
        assert_eq!(ENGINE_LARGE_LIGHTMAPS, 1 << 4);
        assert_eq!(ENGINE_COMPENSATE_QUAKE_BUG, 1 << 5);
        assert_eq!(ENGINE_DISABLE_HDTEXTURES, 1 << 6);
        assert_eq!(ENGINE_COMPUTE_STUDIO_LERP, 1 << 7);
        assert_eq!(ENGINE_THREADED_MAIN_LOOP, 1 << 8);
        assert_eq!(ENGINE_FEATURES_ALL, 0x1FF);
        assert_eq!(ENGINE_FEATURES_ALL, 511);
    }

    #[test]
    fn bits_are_distinct_powers_of_two_in_order() {
        let mut seen = 0u32;
        for (i, feature) in EngineFeature::ALL.iter().enumerate() {
            assert_eq!(feature.bits(), 1 << i);
            assert_eq!(feature.bit_index(), i as u32);
            assert_eq!(seen & feature.bits(), 0, "bits must not overlap");
            seen |= feature.bits();
            assert_eq!(EngineFeature::from_bits(feature.bits()), Some(*feature));
        }
        assert_eq!(seen, ENGINE_FEATURES_ALL);
    }

    #[test]
    fn enum_discriminants_match_c_constants_and_names() {
        assert_eq!(EngineFeature::WriteLargeCoord as u32, ENGINE_WRITE_LARGE_COORD);
        assert_eq!(EngineFeature::BuildSurFMeshes as u32, ENGINE_BUILD_SURFMESHES);
        assert_eq!(EngineFeature::LoadDeluxeData as u32, ENGINE_LOAD_DELUXEDATA);
        assert_eq!(EngineFeature::TransformTraceAabb as u32, ENGINE_TRANSFORM_TRACE_AABB);
        assert_eq!(EngineFeature::LargeLightmaps as u32, ENGINE_LARGE_LIGHTMAPS);
        assert_eq!(EngineFeature::CompensateQuakeBug as u32, ENGINE_COMPENSATE_QUAKE_BUG);
        assert_eq!(EngineFeature::DisableHdTextures as u32, ENGINE_DISABLE_HDTEXTURES);
        assert_eq!(EngineFeature::ComputeStudioLerp as u32, ENGINE_COMPUTE_STUDIO_LERP);
        assert_eq!(EngineFeature::ThreadedMainLoop as u32, ENGINE_THREADED_MAIN_LOOP);
        assert_eq!(EngineFeature::WriteLargeCoord.name(), "ENGINE_WRITE_LARGE_COORD");
        assert_eq!(EngineFeature::ThreadedMainLoop.name(), "ENGINE_THREADED_MAIN_LOOP");
    }

    #[test]
    fn from_bits_rejects_non_single_bits() {
        assert_eq!(EngineFeature::from_bits(0), None);
        assert_eq!(EngineFeature::from_bits(3), None);
        assert_eq!(EngineFeature::from_bits(ENGINE_FEATURES_ALL), None);
        assert_eq!(EngineFeature::from_bits(1 << 9), None);
        assert_eq!(EngineFeature::from_bits(u32::MAX), None);
    }

    #[test]
    fn associated_consts_match_standalone_and_enum() {
        assert_eq!(EngineFeatures::ENGINE_WRITE_LARGE_COORD.bits(), ENGINE_WRITE_LARGE_COORD);
        assert_eq!(EngineFeatures::ENGINE_BUILD_SURFMESHES.bits(), ENGINE_BUILD_SURFMESHES);
        assert_eq!(EngineFeatures::ENGINE_LOAD_DELUXEDATA.bits(), ENGINE_LOAD_DELUXEDATA);
        assert_eq!(EngineFeatures::ENGINE_TRANSFORM_TRACE_AABB.bits(), ENGINE_TRANSFORM_TRACE_AABB);
        assert_eq!(EngineFeatures::ENGINE_LARGE_LIGHTMAPS.bits(), ENGINE_LARGE_LIGHTMAPS);
        assert_eq!(EngineFeatures::ENGINE_COMPENSATE_QUAKE_BUG.bits(), ENGINE_COMPENSATE_QUAKE_BUG);
        assert_eq!(EngineFeatures::ENGINE_DISABLE_HDTEXTURES.bits(), ENGINE_DISABLE_HDTEXTURES);
        assert_eq!(EngineFeatures::ENGINE_COMPUTE_STUDIO_LERP.bits(), ENGINE_COMPUTE_STUDIO_LERP);
        assert_eq!(EngineFeatures::ENGINE_THREADED_MAIN_LOOP.bits(), ENGINE_THREADED_MAIN_LOOP);
        assert_eq!(EngineFeatures::ALL.bits(), ENGINE_FEATURES_ALL);
        for feature in EngineFeature::ALL {
            assert_eq!(feature.flag().bits(), feature.bits());
            assert_eq!(EngineFeatures::from(feature).bits(), feature.bits());
        }
    }

    #[test]
    fn contains_intersects_has_feature() {
        let f = EngineFeatures::ENGINE_WRITE_LARGE_COORD | EngineFeatures::ENGINE_LARGE_LIGHTMAPS;
        assert!(f.contains(EngineFeatures::ENGINE_WRITE_LARGE_COORD));
        assert!(f.contains(f));
        assert!(f.contains(EngineFeatures::empty()));
        assert!(!f.contains(EngineFeatures::ENGINE_BUILD_SURFMESHES));
        assert!(!f.contains(
            EngineFeatures::ENGINE_WRITE_LARGE_COORD | EngineFeatures::ENGINE_BUILD_SURFMESHES
        ));
        assert!(f.intersects(EngineFeatures::ENGINE_LARGE_LIGHTMAPS));
        assert!(!f.intersects(EngineFeatures::ENGINE_LOAD_DELUXEDATA));
        assert!(f.has_feature(EngineFeature::LargeLightmaps));
        assert!(!f.has_feature(EngineFeature::LoadDeluxeData));
        // Аналог C-проверки `host.features & ENGINE_WRITE_LARGE_COORD`.
        assert_ne!(f & EngineFeatures::ENGINE_WRITE_LARGE_COORD, EngineFeatures::empty());
        assert_eq!(f & EngineFeatures::ENGINE_BUILD_SURFMESHES, EngineFeatures::empty());
    }

    #[test]
    fn insert_remove_toggle_report_change() {
        let mut f = EngineFeatures::empty();
        assert!(f.insert(EngineFeatures::ENGINE_WRITE_LARGE_COORD));
        assert!(!f.insert(EngineFeatures::ENGINE_WRITE_LARGE_COORD));
        assert!(f.insert(EngineFeature::LoadDeluxeData.into()));
        assert_eq!(f.bits(), ENGINE_WRITE_LARGE_COORD | ENGINE_LOAD_DELUXEDATA);
        assert!(!f.remove(EngineFeatures::ENGINE_BUILD_SURFMESHES));
        assert!(f.remove(EngineFeatures::ENGINE_WRITE_LARGE_COORD));
        assert_eq!(f.bits(), ENGINE_LOAD_DELUXEDATA);
        assert!(f.toggle(EngineFeatures::ENGINE_LOAD_DELUXEDATA));
        assert_eq!(f, EngineFeatures::empty());
        assert!(!f.toggle(EngineFeatures::empty()));
    }

    #[test]
    fn operators_and_not_match_raw_u32() {
        let a = EngineFeatures::from_bits(0b0000_0011);
        let b = EngineFeatures::from_bits(0b0000_0110);
        assert_eq!((a | b).bits(), 0b111);
        assert_eq!((a & b).bits(), 0b010);
        assert_eq!((a ^ b).bits(), 0b101);
        let mut c = a;
        c |= b;
        assert_eq!(c.bits(), 0b111);
        c &= EngineFeatures::ENGINE_BUILD_SURFMESHES;
        assert_eq!(c.bits(), 0b010);
        c ^= EngineFeatures::ENGINE_BUILD_SURFMESHES | EngineFeatures::ENGINE_LOAD_DELUXEDATA;
        assert_eq!(c.bits(), 0b100); // 0b010 ^ 0b110
        assert_eq!((!EngineFeatures::empty()).bits(), u32::MAX);
        assert_eq!((!EngineFeatures::ALL).bits(), !ENGINE_FEATURES_ALL);
        assert_eq!(u32::from(a), 0b011);
    }

    #[test]
    fn iter_yields_set_features_in_bit_order() {
        let f = EngineFeatures::ALL;
        let got: Vec<_> = f.iter().collect();
        assert_eq!(got, EngineFeature::ALL.to_vec());

        let sparse = EngineFeatures::ENGINE_THREADED_MAIN_LOOP
            | EngineFeatures::ENGINE_WRITE_LARGE_COORD
            | EngineFeatures::ENGINE_LARGE_LIGHTMAPS;
        let got: Vec<_> = sparse.iter().collect();
        assert_eq!(
            got,
            vec![
                EngineFeature::WriteLargeCoord,
                EngineFeature::LargeLightmaps,
                EngineFeature::ThreadedMainLoop,
            ]
        );
        assert_eq!(EngineFeatures::empty().iter().count(), 0);
    }

    #[test]
    fn unknown_bits_preserved_but_not_iterated() {
        // Как сырой `unsigned int` в C: чужой бит не теряется при хранении,
        // но известной фичей не является.
        let f = EngineFeatures::from_bits(ENGINE_WRITE_LARGE_COORD | (1 << 9) | (1 << 31));
        assert_eq!(f.bits(), ENGINE_WRITE_LARGE_COORD | (1 << 9) | (1 << 31));
        assert!(f.has_feature(EngineFeature::WriteLargeCoord));
        let got: Vec<_> = f.iter().collect();
        assert_eq!(got, vec![EngineFeature::WriteLargeCoord]);
    }

    #[test]
    fn default_empty_and_collect_from_features() {
        assert_eq!(EngineFeatures::default(), EngineFeatures::empty());
        assert_eq!(EngineFeatures::default().bits(), 0);
        let collected: EngineFeatures = [
            EngineFeature::BuildSurFMeshes,
            EngineFeature::CompensateQuakeBug,
        ]
        .into_iter()
        .collect();
        assert_eq!(
            collected.bits(),
            ENGINE_BUILD_SURFMESHES | ENGINE_COMPENSATE_QUAKE_BUG
        );
        assert!(collected.has_feature(EngineFeature::CompensateQuakeBug));
    }
}
