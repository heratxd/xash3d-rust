//! Порт `pm_shared/pm_debug.h` (Xash3D, 23 строки) — только объявления
//! четырёх отладочных функций рисования (`PM_ViewEntity`, `PM_DrawBBox`,
//! `PM_ParticleLine`, `PM_ShowClipBox`). Тел функций в этом дереве нет:
//! upstream-реализация (`pm_debug.c`) рисует через колбэки движка
//! (`pmove->pfnPM_Particle` и т.п.), которых у standalone-крейта нет.
//!
//! Поэтому порт без выдуманного поведения: объявления выражены трейтом
//! [`PmDebug`] (реализацию даёт интегратор с движком), плюс свободные
//! обёртки с точными C-именами ([`PM_ViewEntity`], [`PM_DrawBBox`],
//! [`PM_ParticleLine`], [`PM_ShowClipBox`]), которые просто делегируют
//! в трейт.
//!
//! Типы: `vec_t`/`vec3_t` — как в `common/mathlib.h`
//! (`typedef float vec_t; typedef vec_t vec3_t[3];`). Параметр `vec3_t`
//! в C затухает в `vec_t*`; в Rust — `[f32; 3]` по значению (`Copy`),
//! что для вызывающей стороны эквивалентно.

#![allow(non_camel_case_types, non_snake_case)]

/// `vec_t` в C (`typedef float vec_t;`, `common/mathlib.h`) — canonical `xtypes::vec_t`.
pub use xtypes::{vec_t};
/// `vec3_t` в C (`typedef vec_t vec3_t[3];`, `common/mathlib.h`).
pub type vec3_t = [vec_t; 3];

/// Отладочное рисование физического движения — порт объявлений из
/// `pm_debug.h`. Реализация (через колбэки движка) — на интеграторе;
/// сам крейт поведения не выдумывает.
pub trait PmDebug {
    /// C: `void PM_ViewEntity(void);`
    fn pm_view_entity(&mut self);
    /// C: `void PM_DrawBBox(vec3_t mins, vec3_t maxs, vec3_t origin, int pcolor, float life);`
    fn pm_draw_bbox(&mut self, mins: vec3_t, maxs: vec3_t, origin: vec3_t, pcolor: i32, life: f32);
    /// C: `void PM_ParticleLine(vec3_t start, vec3_t end, int pcolor, float life, float vert);`
    fn pm_particle_line(&mut self, start: vec3_t, end: vec3_t, pcolor: i32, life: f32, vert: f32);
    /// C: `void PM_ShowClipBox(void);`
    fn pm_show_clip_box(&mut self);
}

/// C: `void PM_ViewEntity(void);` — делегирует в [`PmDebug::pm_view_entity`].
pub fn PM_ViewEntity<D: PmDebug + ?Sized>(debug: &mut D) {
    debug.pm_view_entity();
}

/// C: `void PM_DrawBBox(vec3_t mins, vec3_t maxs, vec3_t origin, int pcolor, float life);`
/// — делегирует в [`PmDebug::pm_draw_bbox`] с аргументами без изменений.
pub fn PM_DrawBBox<D: PmDebug + ?Sized>(
    debug: &mut D,
    mins: vec3_t,
    maxs: vec3_t,
    origin: vec3_t,
    pcolor: i32,
    life: f32,
) {
    debug.pm_draw_bbox(mins, maxs, origin, pcolor, life);
}

/// C: `void PM_ParticleLine(vec3_t start, vec3_t end, int pcolor, float life, float vert);`
/// — делегирует в [`PmDebug::pm_particle_line`] с аргументами без изменений.
pub fn PM_ParticleLine<D: PmDebug + ?Sized>(
    debug: &mut D,
    start: vec3_t,
    end: vec3_t,
    pcolor: i32,
    life: f32,
    vert: f32,
) {
    debug.pm_particle_line(start, end, pcolor, life, vert);
}

/// C: `void PM_ShowClipBox(void);` — делегирует в [`PmDebug::pm_show_clip_box`].
pub fn PM_ShowClipBox<D: PmDebug + ?Sized>(debug: &mut D) {
    debug.pm_show_clip_box();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий мок: фиксирует каждый вызов трейта как есть.
    #[derive(Debug, Default, PartialEq)]
    enum Call {
        #[default]
        None,
        ViewEntity,
        DrawBBox {
            mins: vec3_t,
            maxs: vec3_t,
            origin: vec3_t,
            pcolor: i32,
            life: f32,
        },
        ParticleLine {
            start: vec3_t,
            end: vec3_t,
            pcolor: i32,
            life: f32,
            vert: f32,
        },
        ShowClipBox,
    }

    #[derive(Debug, Default)]
    struct Recorder {
        calls: Vec<Call>,
    }

    impl PmDebug for Recorder {
        fn pm_view_entity(&mut self) {
            self.calls.push(Call::ViewEntity);
        }
        fn pm_draw_bbox(&mut self, mins: vec3_t, maxs: vec3_t, origin: vec3_t, pcolor: i32, life: f32) {
            self.calls.push(Call::DrawBBox { mins, maxs, origin, pcolor, life });
        }
        fn pm_particle_line(&mut self, start: vec3_t, end: vec3_t, pcolor: i32, life: f32, vert: f32) {
            self.calls.push(Call::ParticleLine { start, end, pcolor, life, vert });
        }
        fn pm_show_clip_box(&mut self) {
            self.calls.push(Call::ShowClipBox);
        }
    }

    #[test]
    fn view_entity_delegates() {
        let mut r = Recorder::default();
        PM_ViewEntity(&mut r);
        assert_eq!(r.calls, [Call::ViewEntity]);
    }

    #[test]
    fn show_clip_box_delegates() {
        let mut r = Recorder::default();
        PM_ShowClipBox(&mut r);
        assert_eq!(r.calls, [Call::ShowClipBox]);
    }

    #[test]
    fn draw_bbox_forwards_args_verbatim() {
        let mut r = Recorder::default();
        PM_DrawBBox(&mut r, [-1.5, -2.0, 0.25], [3.0, 4.5, -6.75], [10.0, -20.0, 30.5], 42, 1.25);
        assert_eq!(
            r.calls,
            [Call::DrawBBox {
                mins: [-1.5, -2.0, 0.25],
                maxs: [3.0, 4.5, -6.75],
                origin: [10.0, -20.0, 30.5],
                pcolor: 42,
                life: 1.25,
            }]
        );
    }

    #[test]
    fn particle_line_forwards_args_verbatim() {
        let mut r = Recorder::default();
        PM_ParticleLine(&mut r, [0.0, 0.0, 0.0], [-7.5, 8.25, 9.0], -3, 0.5, 2.75);
        assert_eq!(
            r.calls,
            [Call::ParticleLine {
                start: [0.0, 0.0, 0.0],
                end: [-7.5, 8.25, 9.0],
                pcolor: -3,
                life: 0.5,
                vert: 2.75,
            }]
        );
    }

    #[test]
    fn calls_keep_order_and_trait_object_works() {
        let mut r = Recorder::default();
        let d: &mut dyn PmDebug = &mut r;
        PM_ViewEntity(d);
        PM_DrawBBox(d, [0.0; 3], [1.0; 3], [2.0; 3], 0, 0.0);
        PM_ParticleLine(d, [0.0; 3], [1.0; 3], 7, 2.0, 3.0);
        PM_ShowClipBox(d);
        assert_eq!(
            r.calls,
            [
                Call::ViewEntity,
                Call::DrawBBox { mins: [0.0; 3], maxs: [1.0; 3], origin: [2.0; 3], pcolor: 0, life: 0.0 },
                Call::ParticleLine { start: [0.0; 3], end: [1.0; 3], pcolor: 7, life: 2.0, vert: 3.0 },
                Call::ShowClipBox,
            ]
        );
    }

    #[test]
    fn vec3_t_is_three_f32() {
        let v: vec3_t = [1.0, 2.0, 3.0];
        assert_eq!(core::mem::size_of::<vec3_t>(), 3 * core::mem::size_of::<vec_t>());
        assert_eq!(v[0] + v[1] + v[2], 6.0);
    }
}
