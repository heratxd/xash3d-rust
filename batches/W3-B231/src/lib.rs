//! Порт `vgui_support/vgui_clip.cpp` (Xash3D): 2D scissor-клиппинг
//! для VGUI — включение сциссора, задание прямоугольника и клип
//! вершин `vpoint_t` с интерполяцией текстурных координат.
//!
//! Статики C (`g_ScissorRect`, `g_bScissor`) свёрнуты в [`Scissor`].
//! Типы `wrect_t` (common/wrect.h), `vpoint_t`/`vec2_t` (engine/vgui_api.h)
//! и `qboolean` (xash3d_types.h) — локальные минимальные версии,
//! помечены `// dedup`. Внешняя зависимость файла одна — макрос
//! `Assert` из движка; он заменён `assert!` и вынесен контрактом
//! трейта [`ScissorHost`] нет (хост даёт только текущее состояние
//! сциссора, клиппинг — чистый код ниже).

/// `qboolean` из xash3d_types.h (C: `int`). // dedup
pub type Qboolean = bool;

/// `vec2_t` из xash3d_types.h: пара float. // dedup
pub type Vec2 = [f32; 2];

/// `wrect_t` из common/wrect.h — поля в исходном порядке
/// (`left, right, top, bottom`). // dedup
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wrect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}
/// `wrect_t` // dedup
pub type WrectT = Wrect;

impl Wrect {
    pub const ZERO: Self = Self { left: 0, right: 0, top: 0, bottom: 0 };
    /// Порядок полей как в C-структуре: `left, right, top, bottom`.
    pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Self { left, right, top, bottom }
    }
}

/// `vpoint_t` из engine/vgui_api.h: экранная точка + текстурная
/// координата вершины VGUI. // dedup
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vpoint {
    pub point: Vec2,
    pub coord: Vec2,
}
/// `vpoint_t` // dedup
pub type VpointT = Vpoint;

impl Vpoint {
    /// `point = (x, y)`, `coord = (u, v)` — как заполняет
    /// `CEngineSurface::InitVertex` в vgui_surf.cpp.
    pub const fn new(x: f32, y: f32, u: f32, v: f32) -> Self {
        Self { point: [x, y], coord: [u, v] }
    }
}

/// `InterpTCoord` (inline в C): линейная интерполяция текстурной
/// координаты. При вырожденном диапазоне (`mins == maxs`) — середина.
pub fn interp_t_coord(val: f32, mins: f32, maxs: f32, t_min: f32, t_max: f32) -> f32 {
    let fl_percent = if mins != maxs {
        (val - mins) / (maxs - mins)
    } else {
        0.5
    };
    t_min + (t_max - t_min) * fl_percent
}

// ============================ scissor state ==================================

/// Состояние сциссора: `g_ScissorRect` + `g_bScissor` из C
/// (нулевая инициализация: rect = {0,0,0,0}, выключен).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scissor {
    rect: Wrect,
    enabled: bool,
}

impl Scissor {
    pub const fn new() -> Self {
        Self { rect: Wrect::ZERO, enabled: false }
    }

    /// `EnableScissor(enable)`.
    pub fn enable_scissor(&mut self, enable: bool) {
        self.enabled = enable;
    }

    /// `SetScissorRect(left, top, right, bottom)`: `Assert(left <= right)`,
    /// `Assert(top <= bottom)` до присваивания — как в C.
    pub fn set_scissor_rect(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        assert!(left <= right);
        assert!(top <= bottom);
        self.rect.left = left;
        self.rect.top = top;
        self.rect.right = right;
        self.rect.bottom = bottom;
    }

    /// Текущий прямоугольник сциссора (`g_ScissorRect`).
    pub fn scissor_rect(&self) -> Wrect {
        self.rect
    }

    /// Включён ли сциссор (`g_bScissor`).
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// `ClipRect(inUL, inLR, pOutUL, pOutLR)`: false — прямоугольник
    /// целиком вне сциссора (в C при этом `point` выходов уже записан,
    /// а `coord` не трогаются — сохранено как есть).
    pub fn clip_rect(
        &self,
        in_ul: &Vpoint,
        in_lr: &Vpoint,
        out_ul: &mut Vpoint,
        out_lr: &mut Vpoint,
    ) -> bool {
        clip_rect_impl(self.enabled, &self.rect, in_ul, in_lr, out_ul, out_lr)
    }

    /// Удобная owned-обёртка: `Some((ul, lr))`, если не отсечён целиком.
    pub fn clip_rect_owned(&self, in_ul: &Vpoint, in_lr: &Vpoint) -> Option<(Vpoint, Vpoint)> {
        let mut out_ul = Vpoint::default();
        let mut out_lr = Vpoint::default();
        if self.clip_rect(in_ul, in_lr, &mut out_ul, &mut out_lr) {
            Some((out_ul, out_lr))
        } else {
            None
        }
    }
}

/// Контракт источника состояния сциссора (dedup: статики
/// `g_ScissorRect`/`g_bScissor` из vgui_clip.cpp). Даёт клиппингу
/// доступ к текущему rect/enabled без привязки к [`Scissor`].
pub trait ScissorHost {
    fn scissor_enabled(&self) -> bool;
    fn scissor_rect(&self) -> Wrect;

    /// `ClipRect` поверх состояния хоста.
    fn clip_rect(
        &self,
        in_ul: &Vpoint,
        in_lr: &Vpoint,
        out_ul: &mut Vpoint,
        out_lr: &mut Vpoint,
    ) -> bool {
        clip_rect_impl(
            self.scissor_enabled(),
            &self.scissor_rect(),
            in_ul,
            in_lr,
            out_ul,
            out_lr,
        )
    }
}

impl ScissorHost for Scissor {
    fn scissor_enabled(&self) -> bool {
        self.enabled
    }
    fn scissor_rect(&self) -> Wrect {
        self.rect
    }
}

/// Ядро `ClipRect` — дословная логика C, включая сравнение
/// `int`-прямоугольника с `float`-точками (int приводится к f32)
/// и частичную запись выходов при полном отсечении.
pub fn clip_rect_impl(
    scissor_enabled: bool,
    scissor_rect: &Wrect,
    in_ul: &Vpoint,
    in_lr: &Vpoint,
    out_ul: &mut Vpoint,
    out_lr: &mut Vpoint,
) -> bool {
    if scissor_enabled {
        // pick whichever left side is larger
        if (scissor_rect.left as f32) > in_ul.point[0] {
            out_ul.point[0] = scissor_rect.left as f32;
        } else {
            out_ul.point[0] = in_ul.point[0];
        }
        // pick whichever right side is smaller
        if (scissor_rect.right as f32) <= in_lr.point[0] {
            out_lr.point[0] = scissor_rect.right as f32;
        } else {
            out_lr.point[0] = in_lr.point[0];
        }
        // pick whichever top side is larger
        if (scissor_rect.top as f32) > in_ul.point[1] {
            out_ul.point[1] = scissor_rect.top as f32;
        } else {
            out_ul.point[1] = in_ul.point[1];
        }
        // pick whichever bottom side is smaller
        if (scissor_rect.bottom as f32) <= in_lr.point[1] {
            out_lr.point[1] = scissor_rect.bottom as f32;
        } else {
            out_lr.point[1] = in_lr.point[1];
        }

        // Check for non-intersecting
        if out_ul.point[0] > out_lr.point[0] || out_ul.point[1] > out_lr.point[1] {
            return false;
        }

        out_ul.coord[0] = interp_t_coord(
            out_ul.point[0],
            in_ul.point[0],
            in_lr.point[0],
            in_ul.coord[0],
            in_lr.coord[0],
        );
        out_lr.coord[0] = interp_t_coord(
            out_lr.point[0],
            in_ul.point[0],
            in_lr.point[0],
            in_ul.coord[0],
            in_lr.coord[0],
        );
        out_ul.coord[1] = interp_t_coord(
            out_ul.point[1],
            in_ul.point[1],
            in_lr.point[1],
            in_ul.coord[1],
            in_lr.coord[1],
        );
        out_lr.coord[1] = interp_t_coord(
            out_lr.point[1],
            in_ul.point[1],
            in_lr.point[1],
            in_ul.coord[1],
            in_lr.coord[1],
        );
    } else {
        *out_ul = *in_ul;
        *out_lr = *in_lr;
    }
    true
}

// ============================ free functions (сигнатуры C) ===================

/// `EnableScissor`.
pub fn enable_scissor(scissor: &mut Scissor, enable: bool) {
    scissor.enable_scissor(enable);
}

/// `SetScissorRect`.
pub fn set_scissor_rect(scissor: &mut Scissor, left: i32, top: i32, right: i32, bottom: i32) {
    scissor.set_scissor_rect(left, top, right, bottom);
}

/// `ClipRect` поверх [`Scissor`].
pub fn clip_rect(
    scissor: &Scissor,
    in_ul: &Vpoint,
    in_lr: &Vpoint,
    out_ul: &mut Vpoint,
    out_lr: &mut Vpoint,
) -> bool {
    scissor.clip_rect(in_ul, in_lr, out_ul, out_lr)
}

/// `ClipRect` поверх любого [`ScissorHost`].
pub fn clip_rect_host<H: ScissorHost>(
    host: &H,
    in_ul: &Vpoint,
    in_lr: &Vpoint,
    out_ul: &mut Vpoint,
    out_lr: &mut Vpoint,
) -> bool {
    host.clip_rect(in_ul, in_lr, out_ul, out_lr)
}

// ============================ тесты ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    fn enabled_scissor(left: i32, top: i32, right: i32, bottom: i32) -> Scissor {
        let mut s = Scissor::new();
        s.set_scissor_rect(left, top, right, bottom);
        s.enable_scissor(true);
        s
    }

    #[test]
    fn interp_t_coord_endpoints_and_degenerate() {
        approx(interp_t_coord(0.0, 0.0, 10.0, 0.0, 2.0), 0.0);
        approx(interp_t_coord(10.0, 0.0, 10.0, 0.0, 2.0), 2.0);
        approx(interp_t_coord(5.0, 0.0, 10.0, 0.0, 2.0), 1.0);
        // mins == maxs -> flPercent = 0.5f
        approx(interp_t_coord(5.0, 3.0, 3.0, 10.0, 20.0), 15.0);
    }

    #[test]
    fn default_state_is_disabled_zero_rect() {
        let s = Scissor::default();
        assert!(!s.is_enabled());
        assert_eq!(s.scissor_rect(), Wrect::ZERO);
    }

    #[test]
    fn disabled_passthrough_copies_inputs() {
        let mut s = enabled_scissor(10, 10, 90, 90);
        s.enable_scissor(false);
        assert!(!s.is_enabled());
        let in_ul = Vpoint::new(0.0, 0.0, 0.0, 0.0);
        let in_lr = Vpoint::new(100.0, 100.0, 1.0, 1.0);
        let mut out_ul = Vpoint::new(9.0, 9.0, 9.0, 9.0);
        let mut out_lr = Vpoint::new(9.0, 9.0, 9.0, 9.0);
        assert!(s.clip_rect(&in_ul, &in_lr, &mut out_ul, &mut out_lr));
        assert_eq!(out_ul, in_ul);
        assert_eq!(out_lr, in_lr);
    }

    #[test]
    fn enabled_no_intersection_needed() {
        let s = enabled_scissor(-10, -10, 200, 200);
        let in_ul = Vpoint::new(0.0, 0.0, 0.0, 0.0);
        let in_lr = Vpoint::new(100.0, 100.0, 1.0, 1.0);
        let mut out_ul = Vpoint::default();
        let mut out_lr = Vpoint::default();
        assert!(s.clip_rect(&in_ul, &in_lr, &mut out_ul, &mut out_lr));
        assert_eq!(out_ul.point, in_ul.point);
        assert_eq!(out_lr.point, in_lr.point);
        approx(out_ul.coord[0], 0.0);
        approx(out_lr.coord[0], 1.0);
        approx(out_ul.coord[1], 0.0);
        approx(out_lr.coord[1], 1.0);
    }

    #[test]
    fn partial_clip_clamps_points_and_interpolates_coords() {
        let s = enabled_scissor(10, 10, 90, 90);
        let in_ul = Vpoint::new(0.0, 0.0, 0.0, 0.0);
        let in_lr = Vpoint::new(100.0, 100.0, 1.0, 1.0);
        let mut out_ul = Vpoint::default();
        let mut out_lr = Vpoint::default();
        assert!(s.clip_rect(&in_ul, &in_lr, &mut out_ul, &mut out_lr));
        assert_eq!(out_ul.point, [10.0, 10.0]);
        assert_eq!(out_lr.point, [90.0, 90.0]);
        approx(out_ul.coord[0], 0.1);
        approx(out_ul.coord[1], 0.1);
        approx(out_lr.coord[0], 0.9);
        approx(out_lr.coord[1], 0.9);
    }

    #[test]
    fn one_sided_clips() {
        // только слева (left > inUL.x, остальное внутри)
        let s = enabled_scissor(25, -100, 1000, 1000);
        let in_ul = Vpoint::new(0.0, 20.0, 0.0, 0.0);
        let in_lr = Vpoint::new(100.0, 60.0, 4.0, 2.0);
        let (ul, lr) = s.clip_rect_owned(&in_ul, &in_lr).unwrap();
        assert_eq!(ul.point, [25.0, 20.0]);
        assert_eq!(lr.point, [100.0, 60.0]);
        approx(ul.coord[0], 1.0); // 25% от [0,4]
        approx(lr.coord[0], 4.0);
        approx(ul.coord[1], 0.0);
        approx(lr.coord[1], 2.0);

        // только снизу (bottom <= inLR.y)
        let s = enabled_scissor(-100, -100, 1000, 40);
        let (_ul, lr) = s.clip_rect_owned(&in_ul, &in_lr).unwrap();
        assert_eq!(lr.point, [100.0, 40.0]);
        // y: (40-20)/(60-20)=0.5 -> v = 0 + (2-0)*0.5 = 1.0
        approx(lr.coord[1], 1.0);
    }

    #[test]
    fn fully_clipped_returns_false_coords_untouched() {
        let s = enabled_scissor(200, 200, 300, 300);
        let in_ul = Vpoint::new(0.0, 0.0, 0.0, 0.0);
        let in_lr = Vpoint::new(100.0, 100.0, 1.0, 1.0);
        let sentinel = Vpoint::new(9.0, 9.0, 9.0, 9.0);
        let mut out_ul = sentinel;
        let mut out_lr = sentinel;
        assert!(!s.clip_rect(&in_ul, &in_lr, &mut out_ul, &mut out_lr));
        // point уже записан (квирк C), coord — нет
        assert_eq!(out_ul.point, [200.0, 200.0]);
        assert_eq!(out_lr.point, [100.0, 100.0]);
        assert_eq!(out_ul.coord, [9.0, 9.0]);
        assert_eq!(out_lr.coord, [9.0, 9.0]);
        assert!(s.clip_rect_owned(&in_ul, &in_lr).is_none());
    }

    #[test]
    fn zero_size_input_uses_midpoint_coord() {
        let s = enabled_scissor(0, 0, 100, 100);
        let in_ul = Vpoint::new(50.0, 50.0, 0.0, 0.0);
        let in_lr = Vpoint::new(50.0, 50.0, 1.0, 2.0);
        let (ul, lr) = s.clip_rect_owned(&in_ul, &in_lr).unwrap();
        assert_eq!(ul.point, [50.0, 50.0]);
        assert_eq!(lr.point, [50.0, 50.0]);
        approx(ul.coord[0], 0.5);
        approx(ul.coord[1], 1.0);
        approx(lr.coord[0], 0.5);
        approx(lr.coord[1], 1.0);
    }

    #[test]
    #[should_panic]
    fn set_scissor_rect_asserts_left_le_right() {
        let mut s = Scissor::new();
        s.set_scissor_rect(10, 0, 5, 10);
    }

    #[test]
    #[should_panic]
    fn set_scissor_rect_asserts_top_le_bottom() {
        let mut s = Scissor::new();
        s.set_scissor_rect(0, 10, 10, 5);
    }

    #[test]
    fn free_functions_and_trait_host() {
        struct FixedHost {
            enabled: bool,
            rect: Wrect,
        }
        impl ScissorHost for FixedHost {
            fn scissor_enabled(&self) -> bool {
                self.enabled
            }
            fn scissor_rect(&self) -> Wrect {
                self.rect
            }
        }

        let host = FixedHost {
            enabled: true,
            // Wrect::new(left, right, top, bottom) — порядок полей C-структуры
            rect: Wrect::new(10, 90, 10, 90),
        };
        let in_ul = Vpoint::new(0.0, 0.0, 0.0, 0.0);
        let in_lr = Vpoint::new(100.0, 100.0, 1.0, 1.0);
        let mut out_ul = Vpoint::default();
        let mut out_lr = Vpoint::default();
        assert!(clip_rect_host(&host, &in_ul, &in_lr, &mut out_ul, &mut out_lr));
        assert_eq!(out_ul.point, [10.0, 10.0]);
        assert_eq!(out_lr.point, [90.0, 90.0]);

        let mut s = Scissor::new();
        set_scissor_rect(&mut s, 0, 0, 50, 50);
        enable_scissor(&mut s, true);
        assert_eq!(s.scissor_rect(), Wrect::new(0, 50, 0, 50));
        assert!(s.is_enabled());
        let mut out_ul = Vpoint::default();
        let mut out_lr = Vpoint::default();
        assert!(clip_rect(&s, &in_ul, &in_lr, &mut out_ul, &mut out_lr));
        assert_eq!(out_lr.point, [50.0, 50.0]);
    }
}
