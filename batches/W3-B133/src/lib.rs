//! Порт `xash3d/mainui/Coord.h` (62 строки, Copyright (C) 2017 a1batross,
//! GPLv2+) — простые типы координат и размера меню.
//!
//! Соответствие C++ -> Rust:
//! - `Point(int,int)` / `Size(int,int)` -> [`Point::new`] / [`Size::new`],
//!   конструкторы по умолчанию (`x=y=0`, `w=h=0`) -> [`Default`]
//!   (и `new(0, 0)`).
//! - `operator+` / `operator-` / `operator+=` / `operator-=` для `Point`
//!   (в C++ параметры — `Point&`, здесь `Copy`-тип по значению).
//! - `Point::operator*(float)` / `operator/(float)` (DEDUP wave2-retry:
//!   трейты `Mul<f32>`/`Div<f32>` каноном `xtypes` не покрыты — orphan rule,
//!   заменены `scale(s, s)` / явным `(coord as f32 / scale) as i32`):
//!   `int * float` promoted во `float`, затем усечение к нулю.
//! - `Point::Scale()` / `Size::Scale()` объявлены в `Coord.h:31,59`,
//!   определены в `BaseMenu.cpp:134-142` через глобальный
//!   `uiStatic.scaleX/scaleY: float` (`BaseMenu.h:96-97`). В этом крейте
//!   глобали нет: метод принимает оба множителя явными параметрами
//!   ([`Point::scale`] / [`Size::scale`]), вызывающий код обязан передать
//!   именно `scaleX`/`scaleY` (см. NEEDS в SUMMARY.md).
//!
//! `int` -> `i32`, `float` -> `f32`, внешних типов нет.
//!
//! Дополнительно к C++ выведены только стандартные трейты
//! (`Copy/Clone/Debug/Default/PartialEq/Eq/Hash`) — в самом `Coord.h`
//! `operator==` нет (он есть в дубле из `Primitive.h`, см. SUMMARY.md).


// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Coord.h/Primitive.h):
// `new`/`scale`/`add`/`sub` и операторы `+ - += -=` — на каноническом типе.
pub use xtypes::{Point, Size};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_default_and_new() {
        // Coord.h:27  Point() { x = y = 0; }
        assert_eq!(Point::default(), Point { x: 0, y: 0 });
        // Coord.h:28  Point(int, int)
        let p = Point::new(3, -4);
        assert_eq!((p.x, p.y), (3, -4));
    }

    #[test]
    fn size_default_and_new() {
        // Coord.h:55  Size() { w = h = 0; }
        assert_eq!(Size::default(), Size { w: 0, h: 0 });
        // Coord.h:56  Size(int, int)
        let s = Size::new(640, 480);
        assert_eq!((s.w, s.h), (640, 480));
    }

    #[test]
    fn point_add_sub_assign() {
        let a = Point::new(10, 20);
        let b = Point::new(3, -5);
        // Coord.h:32-33  operator+ / operator-
        assert_eq!(a + b, Point::new(13, 15));
        assert_eq!(a - b, Point::new(7, 25));
        // Coord.h:35-47  operator+= / operator-=
        let mut c = a;
        c += b;
        assert_eq!(c, Point::new(13, 15));
        c -= b;
        assert_eq!(c, a);
    }

    #[test]
    fn point_mul_div_float_truncates_toward_zero() {
        // Coord.h:49-50  operator*(float) / operator/(float):
        // (int)(coord * scale) — усечение к нулю, не округление и не floor.
        assert_eq!(Point::new(7, -7).scale(0.5, 0.5), Point::new(3, -3));
        assert_eq!(Point::new((10f32 / 3.0) as i32, (-10f32 / 3.0) as i32), Point::new(3, -3));
        assert_eq!(Point::new(4, 9).scale(2.0, 2.0), Point::new(8, 18));
    }

    #[test]
    fn point_scale_uses_separate_x_and_y_factors() {
        // BaseMenu.cpp:136  Point(x * uiStatic.scaleX, y * uiStatic.scaleY)
        let p = Point::new(100, 50);
        assert_eq!(p.scale(1.5, 2.0), Point::new(150, 100));
        assert_eq!(p.scale(1.0, 1.0), p);
        // усечение к нулю при дробном произведении
        assert_eq!(Point::new(-7, 7).scale(0.5, 0.5), Point::new(-3, 3));
    }

    #[test]
    fn size_scale_uses_separate_x_and_y_factors() {
        // BaseMenu.cpp:141  Size(w * uiStatic.scaleX, h * uiStatic.scaleY)
        let s = Size::new(200, 100);
        assert_eq!(s.scale(0.5, 2.0), Size::new(100, 200));
        assert_eq!(s.scale(1.0, 1.0), s);
        assert_eq!(Size::new(-7, 7).scale(0.5, 1.5), Size::new(-3, 10));
    }
}
