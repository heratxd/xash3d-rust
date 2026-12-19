//! Порт `xash3d/engine/client/gamma.c` (64 строки) в standalone-крейт.
//!
//! В C две статические таблицы `gammatable`/`texgammatable` (`byte[256]`),
//! заполняемые [`GammaTables::build_gamma_table`] == C `BuildGammaTable`, и два
//! аксессора `TextureToGamma`/`TextureToTexGamma`. В Rust статики заменены
//! структурой [`GammaTables`] (zero-init как C `static`), свободного глобального
//! состояния нет.
//!
//! OS gamma-ramp в исходном файле отсутствует (нет `SetDeviceGammaRamp`/
//! SDL/XRandR — только таблицы; вызовы `BuildGammaTable` живут в `vid_*`).
//! Поэтому шов под платформенный ramp — локальный трейт [`GammaRamp`] с
//! default-реализацией: таблица считается, шторка/OS-вызова нет, `apply_ramp`
//! возвращает `false`. Платформенный бэкенд при интеграции реализует трейт сам.

#![allow(non_camel_case_types, non_snake_case)]

/// integrator: dedup — C: `typedef unsigned char byte;` (здесь локальный `u8`).
pub type byte = u8;

/// C: `#define MIN_GAMMA 1.8f` (`common.h:1102`).
pub const MIN_GAMMA: f32 = 1.8;
/// C: `#define MAX_GAMMA 7.0f` (`common.h:1101`).
pub const MAX_GAMMA: f32 = 7.0;
/// Нижняя граница `texGamma` в `gamma.c:34` — литерал `1.0f`.
pub const MIN_TEX_GAMMA: f32 = 1.0;
/// Верхняя граница `texGamma` в `gamma.c:34` — литерал `15.0f`.
pub const MAX_TEX_GAMMA: f32 = 15.0;

/// C-макрос `bound(low, num, high)` = `boundmin(boundmax(num, high), low)`
/// (`mathlib.h:119-121`), пословно, включая NaN: сравнение с NaN ложно,
/// поэтому NaN даёт `high`, `+inf` — `high`, `-inf` — `low`.
/// (`f32::clamp` так не делает и паникует на NaN-границах.)
#[inline]
fn bound_f(low: f32, num: f32, high: f32) -> f32 {
    let num = if num < high { num } else { high };
    if num >= low { num } else { low }
}

/// Целочисленный `bound(0, inf, 255)` из `gamma.c:42,49`.
#[inline]
fn bound_i(low: i32, num: i32, high: i32) -> i32 {
    let num = if num < high { num } else { high };
    if num >= low { num } else { low }
}

/// C: две статические таблицы. Поля — публичные, C-имена сохранены.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GammaTables {
    /// C: `static byte gammatable[256];` — экранная гамма-коррекция:
    /// `255 * pow(i/255, 2.2/texGamma)` с округлением `+0.5`.
    pub gammatable: [byte; 256],
    /// C: `static byte texgammatable[256];` — палитра в экранную гамму:
    /// `255 * pow(i/255, texGamma/gamma)` с усечением.
    pub texgammatable: [byte; 256],
}

impl Default for GammaTables {
    fn default() -> Self {
        Self::new()
    }
}

impl GammaTables {
    /// Нулевые таблицы — как C-`static` до первого `BuildGammaTable`.
    pub const fn new() -> Self {
        Self {
            gammatable: [0; 256],
            texgammatable: [0; 256],
        }
    }

    /// C: `BuildGammaTable(float gamma, float texGamma)` — 1:1, включая
    /// типы промежуточных вычислений: деление `i/255.f` и показатель — `float`,
    /// `pow` в C — двойной, умножение на 255 — в `double`.
    pub fn build_gamma_table(&mut self, gamma: f32, texGamma: f32) {
        let g_clamped = bound_f(MIN_GAMMA, gamma, MAX_GAMMA);
        let tex_clamped = bound_f(MIN_TEX_GAMMA, texGamma, MAX_TEX_GAMMA);

        let g = 1.0f32 / g_clamped;
        let g1 = tex_clamped * g;

        for (i, out) in self.texgammatable.iter_mut().enumerate() {
            let base = (i as f32 / 255.0f32) as f64;
            // C: inf = 255 * pow(...); присваивание int усекает к нулю.
            let inf = (255.0 * base.powf(g1 as f64)) as i32;
            *out = bound_i(0, inf, 255) as byte;
        }

        let exp = 2.2f32 / tex_clamped;
        for (i, out) in self.gammatable.iter_mut().enumerate() {
            let base = (i as f32 / 255.0f32) as f64;
            let f = 255.0 * base.powf(exp as f64);
            // C: inf = (int)(f + 0.5f) — округление вверх на .5, не усечение.
            let inf = (f + 0.5f32 as f64) as i32;
            *out = bound_i(0, inf, 255) as byte;
        }
    }

    /// C: `TextureToGamma(byte b)` → `gammatable[b]` (C-версия `bound` закомментирована).
    pub fn texture_to_gamma(&self, b: byte) -> byte {
        self.gammatable[b as usize]
    }

    /// C: `TextureToTexGamma(byte b)` → `texgammatable[b]`.
    pub fn texture_to_tex_gamma(&self, b: byte) -> byte {
        self.texgammatable[b as usize]
    }
}

/// Свободный C-стиль: построить свежие таблицы одним вызовом.
pub fn build_gamma_table(gamma: f32, texGamma: f32) -> GammaTables {
    let mut t = GammaTables::new();
    t.build_gamma_table(gamma, texGamma);
    t
}

/// Шов под OS gamma-ramp (в `gamma.c` его нет — только таблицы).
///
/// Default-impl ничего не делает и возвращает `false`: вызывающий код сам
/// решает, что табличная (софтверная) коррекция и есть результат.
/// Платформа (Win32 `SetDeviceGammaRamp`, XRandR, SDL) при интеграции
/// реализует `apply_ramp` поверх готовых [`GammaTables`].
pub trait GammaRamp {
    /// Применить ramp из таблиц. `false` = ramp не применён (unsupported/no-op).
    fn apply_ramp(&self, _tables: &GammaTables) -> bool {
        false
    }
}

/// Default-бэкенд: только таблицы, без OS-вызовов.
pub struct NoOpGammaRamp;

impl GammaRamp for NoOpGammaRamp {}

/// Построить таблицы и (опционально) применить ramp через трейт.
/// Возвращает таблицы и флаг `ramp_applied`.
pub fn build_and_apply<R: GammaRamp>(
    ramp: &R,
    gamma: f32,
    texGamma: f32,
) -> (GammaTables, bool) {
    let tables = build_gamma_table(gamma, texGamma);
    let applied = ramp.apply_ramp(&tables);
    (tables, applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Spot-значения сверены с реальным C-кодом (gcc, -O2, та же формула):
    // индексы [0,1,2,16,32,64,100,128,192,254,255].
    const IDX: [usize; 11] = [0, 1, 2, 16, 32, 64, 100, 128, 192, 254, 255];

    fn spots(t: &GammaTables) -> ([u8; 11], [u8; 11]) {
        let mut tex = [0u8; 11];
        let mut gam = [0u8; 11];
        for (k, &i) in IDX.iter().enumerate() {
            tex[k] = t.texgammatable[i];
            gam[k] = t.gammatable[i];
        }
        (tex, gam)
    }

    #[test]
    fn zero_initialized_like_c_static() {
        let t = GammaTables::new();
        assert_eq!(t, GammaTables::default());
        assert!(t.gammatable.iter().all(|&x| x == 0));
        assert!(t.texgammatable.iter().all(|&x| x == 0));
        assert_eq!(t.texture_to_gamma(200), 0);
        assert_eq!(t.texture_to_tex_gamma(200), 0);
    }

    #[test]
    fn spot_2_2_identity() {
        // gamma == texGamma == 2.2: tex-показатель 1.0 (identity),
        // gamma-показатель 2.2/2.2 = 1.0 (identity).
        let (tex, gam) = spots(&build_gamma_table(2.2, 2.2));
        assert_eq!(tex, [0, 1, 2, 16, 32, 64, 100, 128, 192, 254, 255]);
        assert_eq!(gam, [0, 1, 2, 16, 32, 64, 100, 128, 192, 254, 255]);
    }

    #[test]
    fn spot_1_8_1_8() {
        let (tex, gam) = spots(&build_gamma_table(1.8, 1.8));
        assert_eq!(tex, [0, 1, 2, 16, 32, 64, 100, 128, 192, 254, 255]);
        assert_eq!(gam, [0, 0, 1, 9, 20, 47, 81, 110, 180, 254, 255]);
    }

    #[test]
    fn spot_1_0_clamped_to_min() {
        // gamma=1.0 -> bound в 1.8; texGamma=1.0 в пределах [1,15].
        let (tex, gam) = spots(&build_gamma_table(1.0, 1.0));
        assert_eq!(tex, [0, 11, 17, 54, 80, 118, 151, 173, 217, 254, 255]);
        assert_eq!(gam, [0, 0, 0, 1, 3, 12, 33, 56, 137, 253, 255]);
    }

    #[test]
    fn spot_out_of_range_clamps() {
        // (0,0) == (1.0,1.0) после clamp; (100,100) == gamma 7.0, tex 15.0.
        let (tex, gam) = spots(&build_gamma_table(0.0, 0.0));
        assert_eq!(tex[1], 11);
        assert_eq!(gam[7], 56); // IDX[7] == 128
        let (tex, gam) = spots(&build_gamma_table(100.0, 100.0));
        assert_eq!(tex, [0, 0, 0, 0, 2, 13, 34, 58, 138, 252, 255]);
        assert_eq!(gam, [0, 113, 125, 170, 188, 208, 222, 230, 245, 255, 255]);
    }

    #[test]
    fn spot_2_5_2_0() {
        let (tex, gam) = spots(&build_gamma_table(2.5, 2.0));
        assert_eq!(tex, [0, 3, 5, 27, 48, 84, 120, 146, 203, 254, 255]);
        assert_eq!(gam, [0, 1, 1, 12, 26, 56, 91, 119, 187, 254, 255]);
    }

    #[test]
    fn endpoints_monotonic_and_method_api() {
        let mut t = GammaTables::new();
        t.build_gamma_table(3.0, 1.0);
        for tab in [&t.gammatable, &t.texgammatable] {
            assert_eq!(tab[0], 0);
            assert_eq!(tab[255], 255);
            assert!(tab.windows(2).all(|w| w[0] <= w[1]));
        }
        assert_eq!(t.texture_to_tex_gamma(128), 202);
        assert_eq!(t.texture_to_gamma(128), 56);
        assert_eq!(t.texture_to_gamma(255), 255);
    }

    #[test]
    fn bound_nan_and_inf_match_c_macros() {
        assert_eq!(bound_f(1.8, f32::NAN, 7.0), 7.0);
        assert_eq!(bound_f(1.8, f32::INFINITY, 7.0), 7.0);
        assert_eq!(bound_f(1.8, f32::NEG_INFINITY, 7.0), 1.8);
        assert_eq!(bound_f(1.8, 0.0, 7.0), 1.8);
        assert_eq!(bound_f(1.8, 99.0, 7.0), 7.0);
        assert_eq!(bound_f(1.8, 2.2, 7.0), 2.2);
        // NaN-gamma ведёт себя как gamma=MAX в C (boundmax -> high).
        assert_eq!(
            build_gamma_table(f32::NAN, 1.0).texgammatable,
            build_gamma_table(7.0, 1.0).texgammatable
        );
    }

    #[test]
    fn default_ramp_is_noop_but_table_built() {
        let (t, applied) = build_and_apply(&NoOpGammaRamp, 2.2, 2.2);
        assert!(!applied);
        assert_eq!(t.texture_to_gamma(128), 128);
        assert_eq!(NoOpGammaRamp.apply_ramp(&t), false);
    }
}
