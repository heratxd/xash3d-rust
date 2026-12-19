//! Порт `xash3d/mainui/Primitive.h` (242 строки) — примитивы главного
//! меню: битовые/диапазонные хелперы, enum'ы флагов меню и выравнивания,
//! типы `Point` / `Size` / `Rect` с операторами.
//!
//! Перенесено точно, включая два бага оригинала (verbatim, см. ниже):
//! - `Size::operator==` сравнивает `w == a.w && w == a.w` (h игнорируется);
//! - свободный `operator-(Point, Size)` прибавляет, а не вычитает.
//! `Point::operator-=(Size)` и `Size`-операторы при этом корректны, как в C++.
//!
//! Интегратору: dedup — `Point`/`Size`/`Rect` локальные, это каноничное
//! определение для mainui; при слиянии батчей не должно быть второго.
//! `Scale()` в оригинале объявлен здесь, а определён в `BaseMenu.cpp`
//! через глобалку `uiStatic.scaleX/scaleY` — в Rust факторы передаются
//! параметрами (`scale_with` / `Scale(sx, sy)`), см. SUMMARY.md (NEEDS).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::hash::{Hash, Hasher};
use std::ops::{Add, AddAssign, BitAnd, BitAndAssign, BitOrAssign, Div, Mul, Not, Sub, SubAssign};

// ---------------------------------------------------------------------------
// Макросы/шаблоны оригинала: BIT, isrange, bound, Q_min/Q_max, SetBits...
// ---------------------------------------------------------------------------

/// C-макрос `BIT(n) = (1U << (n))`. В Rust — const fn с тем же именем;
/// `BIT(31)` укладывается в `u32`, как `1U` в C++.
pub const fn BIT(n: u32) -> u32 {
    1u32 << n
}

/// C++ template `isrange(min, value, max)`: `value >= min && value <= max`.
pub fn isrange<T: PartialOrd + Copy>(min: T, value: T, max: T) -> bool {
    value >= min && value <= max
}

/// C-макрос `bound(min, num, max)`:
/// `num >= min ? (num < max ? num : max) : min`.
/// (Макрос в C++ вычислял `num` до трёх раз; функция — один раз.)
/// При `min > max` возвращает `min` при `num < min`, иначе `max` — как макрос.
pub fn bound<T: PartialOrd + Copy>(min: T, num: T, max: T) -> T {
    if num >= min {
        if num < max {
            num
        } else {
            max
        }
    } else {
        min
    }
}

/// C-макрос `Q_min(a, b)`.
pub fn Q_min<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a < b {
        a
    } else {
        b
    }
}

/// C-макрос `Q_max(a, b)`.
pub fn Q_max<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a < b {
        b
    } else {
        a
    }
}

/// C-макрос `SetBits(iBitVector, bits)`: `iBitVector |= bits`.
pub fn SetBits<T: BitOrAssign>(i_bit_vector: &mut T, bits: T) {
    *i_bit_vector |= bits;
}

/// C-макрос `ClearBits(iBitVector, bits)`: `iBitVector &= ~bits`.
pub fn ClearBits<T: BitAndAssign + Not<Output = T>>(i_bit_vector: &mut T, bits: T) {
    *i_bit_vector &= !bits;
}

/// C-макрос `FBitSet(iBitVector, bit)` = `(iBitVector & bit)`.
/// В C++ результат — само значение `&` (истина как ненулевое);
/// в Rust возвращаем `bool` (результат `!= 0`).
pub fn FBitSet<T>(i_bit_vector: T, bit: T) -> bool
where
    T: Copy + BitAnd<Output = T> + PartialEq + Default,
{
    (i_bit_vector & bit) != T::default()
}

// ---------------------------------------------------------------------------
// Engine constants (безымянные enum в C++)
// ---------------------------------------------------------------------------

/// `GAME_NORMAL = 0`.
pub const GAME_NORMAL: i32 = 0;
/// `GAME_SINGLEPLAYER_ONLY = 1`.
pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
/// `GAME_MULTIPLAYER_ONLY = 2`.
pub const GAME_MULTIPLAYER_ONLY: i32 = 2;

/// `KEY_CONSOLE = 0`.
pub const KEY_CONSOLE: i32 = 0;
/// `KEY_GAME = 1`.
pub const KEY_GAME: i32 = 1;
/// `KEY_MENU = 2`.
pub const KEY_MENU: i32 = 2;

/// Флаги пунктов меню `QMF_*` (C: `BIT(n)`, тип `unsigned int` -> `u32`).
/// `QMF_ACT_ONRELEASE = BIT(10)` в оригинале закомментирован (deprecated)
/// и не перенесён.
pub const QMF_GRAYED: u32 = BIT(1);
/// Disables any input.
pub const QMF_INACTIVE: u32 = BIT(2);
pub const QMF_DROPSHADOW: u32 = BIT(4);
/// Don't play sounds.
pub const QMF_SILENT: u32 = BIT(5);
pub const QMF_HASMOUSEFOCUS: u32 = BIT(6);
/// Only mouse input allowed.
pub const QMF_MOUSEONLY: u32 = BIT(7);
/// draw notify at right screen side.
pub const QMF_NOTIFY: u32 = BIT(9);
pub const QMF_HASKEYBOARDFOCUS: u32 = BIT(11);
/// modal windows. Will grab key, char and mousemove events.
pub const QMF_DIALOG: u32 = BIT(12);
/// disables CalcPosition and CalcSizes. (Написание как в оригинале.)
pub const QMF_DISABLESCAILING: u32 = BIT(13);
/// don't care if item have focus, it must get events anyway.
pub const QMF_EVENTSIGNOREFOCUS: u32 = BIT(14);
/// INTERNAL USE ONLY: window is closing right now and we need only draw animation.
pub const QMF_CLOSING: u32 = BIT(29);
/// INTERNAL USE ONLY: parent set this flag and don't want to draw this control.
pub const QMF_HIDDENBYPARENT: u32 = BIT(30);
/// INTERNAL USE ONLY: Use Show/Hide/SetVisibility/ToggleVisibility.
pub const QMF_HIDDEN: u32 = BIT(31);

// ---------------------------------------------------------------------------
// Enum'ы с именами в C++
// ---------------------------------------------------------------------------

/// C: `enum ETextAlignment`. Комбинации — побитовые OR отдельных битов:
/// TOPLEFT=1|4=5, TOPRIGHT=1|8=9, BOTTOMLEFT=2|4=6, BOTTOMRIGHT=2|8=10.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ETextAlignment {
    #[default]
    QM_CENTER = 0,
    QM_TOP = 1 << 0,
    QM_BOTTOM = 1 << 1,
    QM_LEFT = 1 << 2,
    QM_RIGHT = 1 << 3,
    QM_TOPLEFT = (1 << 0) | (1 << 2),
    QM_TOPRIGHT = (1 << 0) | (1 << 3),
    QM_BOTTOMLEFT = (1 << 1) | (1 << 2),
    QM_BOTTOMRIGHT = (1 << 1) | (1 << 3),
}

impl ETextAlignment {
    /// Числовое значение варианта (C `int`).
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// C: `enum EFocusAnimation`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EFocusAnimation {
    #[default]
    QM_NOFOCUSANIMATION = 0,
    /// just simple hightlight
    QM_HIGHLIGHTIFFOCUS = 1,
    /// pulse animation
    QM_PULSEIFFOCUS = 2,
}

impl EFocusAnimation {
    /// Числовое значение варианта.
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// C: `enum ELetterCase`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ELetterCase {
    #[default]
    QM_NOLETTERCASE = 0,
    QM_LOWERCASE = 1,
    QM_UPPERCASE = 2,
}

impl ELetterCase {
    /// Числовое значение варианта.
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// C: `enum ERenderMode`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ERenderMode {
    /// normal RGB picture, ignore alpha
    #[default]
    QM_DRAWNORMAL = 0,
    /// holes
    QM_DRAWHOLES = 1,
    /// RGBA
    QM_DRAWTRANS = 2,
    /// additive
    QM_DRAWADDITIVE = 3,
}

impl ERenderMode {
    /// Числовое значение варианта.
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

// ---------------------------------------------------------------------------
// Point / Size / Rect (локальные типы, dedup: единственное определение)
// ---------------------------------------------------------------------------

/// C: `struct Point { int x, y; ... }` (Default = (0, 0)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    /// C: `Point(int x, int y)`.
    pub fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }

    /// C: `Point::Scale()` из `BaseMenu.cpp`:
    /// `Point(x * uiStatic.scaleX, y * uiStatic.scaleY)` — `int` умножается
    /// на `float`, результат усекается к `int`. Здесь факторы — параметры
    /// (в C++ это глобалка `uiStatic`, см. NEEDS в SUMMARY.md).
    pub fn scale_with(&self, scale_x: f32, scale_y: f32) -> Point {
        Point::new((self.x as f32 * scale_x) as i32, (self.y as f32 * scale_y) as i32)
    }

    /// То же, что `scale_with`, под именем оригинала.
    pub fn Scale(&self, scale_x: f32, scale_y: f32) -> Point {
        self.scale_with(scale_x, scale_y)
    }
}

impl Add<Point> for Point {
    type Output = Point;
    fn add(self, b: Point) -> Point {
        Point::new(self.x + b.x, self.y + b.y)
    }
}

impl Sub<Point> for Point {
    type Output = Point;
    fn sub(self, b: Point) -> Point {
        Point::new(self.x - b.x, self.y - b.y)
    }
}

impl AddAssign<Point> for Point {
    fn add_assign(&mut self, a: Point) {
        self.x += a.x;
        self.y += a.y;
    }
}

impl SubAssign<Point> for Point {
    fn sub_assign(&mut self, a: Point) {
        self.x -= a.x;
        self.y -= a.y;
    }
}

/// C: свободный `operator+(const Point&, const Size&)`.
impl Add<Size> for Point {
    type Output = Point;
    fn add(self, b: Size) -> Point {
        Point::new(self.x + b.w, self.y + b.h)
    }
}

/// BUG оригинала (сохраён verbatim): свободный `operator-(Point, Size)`
/// в C++ прибавляет (`a.x + b.w, a.y + b.h`) — то же, что `+`.
/// Корректное вычитание — только через `Point -= Size` (`SubAssign<Size>`).
impl Sub<Size> for Point {
    type Output = Point;
    fn sub(self, b: Size) -> Point {
        Point::new(self.x + b.w, self.y + b.h)
    }
}

/// C: `Point& operator+=(const Size&)` — вычитание/прибавление корректны.
impl AddAssign<Size> for Point {
    fn add_assign(&mut self, a: Size) {
        self.x += a.w;
        self.y += a.h;
    }
}

impl SubAssign<Size> for Point {
    fn sub_assign(&mut self, a: Size) {
        self.x -= a.w;
        self.y -= a.h;
    }
}

/// C: `Point operator*(const float scale)` — `(int)(x * scale)`, усечение.
impl Mul<f32> for Point {
    type Output = Point;
    fn mul(self, scale: f32) -> Point {
        Point::new((self.x as f32 * scale) as i32, (self.y as f32 * scale) as i32)
    }
}

/// C: `Point operator/(const float scale)` — `(int)(x / scale)`, усечение.
/// Деление на 0.0f в C++ — UB; в Rust `as i32` насыщает к MAX/MIN.
impl Div<f32> for Point {
    type Output = Point;
    fn div(self, scale: f32) -> Point {
        Point::new((self.x as f32 / scale) as i32, (self.y as f32 / scale) as i32)
    }
}

/// C: `struct Size { int w, h; ... }` (Default = (0, 0)).
/// `PartialEq` повторяет баг оригинала: сравнивается только `w`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

impl Size {
    /// C: `Size(int w, int h)`.
    pub fn new(w: i32, h: i32) -> Self {
        Size { w, h }
    }

    /// `Size(self.w, a.h + self.h)` как в C++.
    pub fn add_vertical(&self, a: &Size) -> Size {
        Size::new(self.w, a.h + self.h)
    }

    /// То же, что `add_vertical`, под именем оригинала.
    pub fn AddVertical(&self, a: &Size) -> Size {
        self.add_vertical(a)
    }

    /// `Size(self.w + a.w, self.h)` как в C++.
    pub fn add_horizontal(&self, a: &Size) -> Size {
        Size::new(self.w + a.w, self.h)
    }

    /// То же, что `add_horizontal`, под именем оригинала.
    pub fn AddHorizontal(&self, a: &Size) -> Size {
        self.add_horizontal(a)
    }

    /// C: `Size::Scale()` из `BaseMenu.cpp`:
    /// `Size(w * uiStatic.scaleX, h * uiStatic.scaleY)`, усечение к `int`;
    /// факторы — параметрами (см. `Point::scale_with`).
    pub fn scale_with(&self, scale_x: f32, scale_y: f32) -> Size {
        Size::new((self.w as f32 * scale_x) as i32, (self.h as f32 * scale_y) as i32)
    }

    /// То же, что `scale_with`, под именем оригинала.
    pub fn Scale(&self, scale_x: f32, scale_y: f32) -> Size {
        self.scale_with(scale_x, scale_y)
    }
}

/// BUG оригинала (verbatim): `return w == a.w && w == a.w;` — `h` не участвует.
impl PartialEq for Size {
    fn eq(&self, other: &Size) -> bool {
        self.w == other.w && self.w == other.w
    }
}

impl Eq for Size {}

/// Хеш согласован с (багнутым) `PartialEq`: только по `w`.
impl Hash for Size {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.w.hash(state);
    }
}

impl Add<Size> for Size {
    type Output = Size;
    fn add(self, b: Size) -> Size {
        Size::new(self.w + b.w, self.h + b.h)
    }
}

impl Sub<Size> for Size {
    type Output = Size;
    fn sub(self, b: Size) -> Size {
        Size::new(self.w - b.w, self.h - b.h)
    }
}

/// C: `Size operator*(const float scale)` — `(int)(w * scale)`, усечение.
impl Mul<f32> for Size {
    type Output = Size;
    fn mul(self, scale: f32) -> Size {
        Size::new((self.w as f32 * scale) as i32, (self.h as f32 * scale) as i32)
    }
}

/// C: `Size operator/(const float scale)` — `(int)(w / scale)`, усечение.
/// Деление на 0.0f: в Rust насыщение, в C++ UB.
impl Div<f32> for Size {
    type Output = Size;
    fn div(self, scale: f32) -> Size {
        Size::new((self.w as f32 / scale) as i32, (self.h as f32 / scale) as i32)
    }
}

/// C: `struct Rect { Point pt; Size sz; }` — прямоугольник в screen space.
/// `PartialEq`/`Eq` выведены (в C++ `operator==` у `Rect` нет) и наследуют
/// баг `Size::==` по полю `sz.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub pt: Point,
    pub sz: Size,
}

impl Rect {
    /// C: `Rect(int x, int y, int w, int h)`.
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect {
            pt: Point::new(x, y),
            sz: Size::new(w, h),
        }
    }

    /// C: `Rect(Point pt, Size sz)`.
    pub fn from_point_size(pt: Point, sz: Size) -> Rect {
        Rect { pt, sz }
    }

    /// C: `Rect::IsInside(const Rect& b)`. Комментарий оригинала —
    /// «true if this rect overlaps», по коду — `b` целиком внутри `self`
    /// (левая/правая границы включительно):
    /// `l2.x >= l1.x && r2.x <= r1.x && l2.y >= l1.y && r2.y <= r1.y`,
    /// где `r = pt + sz` (как `pt.x + sz.w` в C++).
    pub fn is_inside(&self, b: &Rect) -> bool {
        let l1 = self.pt;
        let l2 = b.pt;
        let r1 = Point::new(self.pt.x + self.sz.w, self.pt.y + self.sz.h);
        let r2 = Point::new(b.pt.x + b.sz.w, b.pt.y + b.sz.h);
        l2.x >= l1.x && r2.x <= r1.x && l2.y >= l1.y && r2.y <= r1.y
    }

    /// То же, что `is_inside`, под именем оригинала.
    pub fn IsInside(&self, b: &Rect) -> bool {
        self.is_inside(b)
    }
}

impl From<(Point, Size)> for Rect {
    fn from(v: (Point, Size)) -> Rect {
        Rect::from_point_size(v.0, v.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_and_consts() {
        assert_eq!(BIT(0), 1);
        assert_eq!(BIT(31), 1u32 << 31);
        assert_eq!(QMF_GRAYED, 2);
        assert_eq!(QMF_NOTIFY, 512);
        assert_eq!(QMF_DISABLESCAILING, 8192);
        assert_eq!(QMF_CLOSING, 1u32 << 29);
        assert_eq!(QMF_HIDDENBYPARENT, 1u32 << 30);
        assert_eq!(QMF_HIDDEN, 1u32 << 31);
        assert_eq!(GAME_SINGLEPLAYER_ONLY, 1);
        assert_eq!(GAME_MULTIPLAYER_ONLY, 2);
        assert_eq!(KEY_GAME, 1);
        assert_eq!(KEY_MENU, 2);
    }

    #[test]
    fn enums_values() {
        assert_eq!(ETextAlignment::QM_CENTER as i32, 0);
        assert_eq!(ETextAlignment::QM_TOPLEFT as i32, 5);
        assert_eq!(ETextAlignment::QM_TOPRIGHT as i32, 9);
        assert_eq!(ETextAlignment::QM_BOTTOMLEFT as i32, 6);
        assert_eq!(ETextAlignment::QM_BOTTOMRIGHT as i32, 10);
        assert_eq!(EFocusAnimation::QM_PULSEIFFOCUS as i32, 2);
        assert_eq!(ELetterCase::QM_UPPERCASE as i32, 2);
        assert_eq!(ERenderMode::QM_DRAWADDITIVE as i32, 3);
        assert_eq!(ETextAlignment::QM_TOP.as_i32(), 1);
        assert_eq!(ERenderMode::default(), ERenderMode::QM_DRAWNORMAL);
    }

    #[test]
    fn range_helpers() {
        assert!(isrange(0, 5, 10));
        assert!(isrange(0, 0, 10));
        assert!(isrange(0, 10, 10));
        assert!(!isrange(0, -1, 10));
        assert!(!isrange(0, 11, 10));
        assert_eq!(bound(0, 5, 10), 5);
        assert_eq!(bound(0, -3, 10), 0);
        assert_eq!(bound(0, 15, 10), 10);
        // min > max: num < min -> min (как макрос)
        assert_eq!(bound(10, 5, 0), 10);
        assert_eq!(Q_min(3, 7), 3);
        assert_eq!(Q_max(3, 7), 7);
        assert_eq!(Q_min(2.5f32, 1.5f32), 1.5);
    }

    #[test]
    fn bit_helpers() {
        let mut v: u32 = 0;
        SetBits(&mut v, 0b0101);
        assert_eq!(v, 0b0101);
        assert!(FBitSet(v, 0b0001));
        assert!(!FBitSet(v, 0b0010));
        ClearBits(&mut v, 0b0001);
        assert_eq!(v, 0b0100);
    }

    #[test]
    fn point_ops() {
        let p = Point::new(3, 4);
        assert_eq!(p + Point::new(1, 2), Point::new(4, 6));
        assert_eq!(p - Point::new(1, 2), Point::new(2, 2));
        assert_eq!(Point::default(), Point::new(0, 0));
        let mut q = p;
        q += Point::new(1, 1);
        assert_eq!(q, Point::new(4, 5));
        q -= Point::new(1, 1);
        assert_eq!(q, p);
        // += / -= с Size корректны:
        let mut r = p;
        r += Size::new(10, 20);
        assert_eq!(r, Point::new(13, 24));
        r -= Size::new(10, 20);
        assert_eq!(r, p);
        // p + Size:
        assert_eq!(p + Size::new(10, 20), Point::new(13, 24));
        // BUG оригинала: p - Size прибавляет (verbatim):
        assert_eq!(p - Size::new(10, 20), Point::new(13, 24));
    }

    #[test]
    fn point_mul_div_scale() {
        // усечение к нулю, как (int)(x * scale) в C++:
        assert_eq!(Point::new(7, -7) * 0.5f32, Point::new(3, -3));
        assert_eq!(Point::new(7, -7) / 2.0f32, Point::new(3, -3));
        assert_eq!(Point::new(10, 20).scale_with(0.5, 2.0), Point::new(5, 40));
        assert_eq!(Point::new(10, 20).Scale(1.5, 0.25), Point::new(15, 5));
    }

    #[test]
    fn size_ops() {
        let s = Size::new(10, 20);
        let sum = s + Size::new(1, 2);
        assert_eq!((sum.w, sum.h), (11, 22));
        let diff = s - Size::new(1, 2);
        assert_eq!((diff.w, diff.h), (9, 18));
        assert_eq!(s.AddVertical(&Size::new(99, 5)).h, 25);
        assert_eq!(s.AddVertical(&Size::new(99, 5)).w, 10);
        assert_eq!(s.add_horizontal(&Size::new(5, 99)).w, 15);
        assert_eq!(s.add_horizontal(&Size::new(5, 99)).h, 20);
        let m = Size::new(7, 9) * 2.0f32;
        assert_eq!((m.w, m.h), (14, 18));
        let d = Size::new(7, 9) / 2.0f32;
        assert_eq!((d.w, d.h), (3, 4));
        let sc = Size::new(10, 20).scale_with(1.5, 0.5);
        assert_eq!((sc.w, sc.h), (15, 10));
        assert_eq!(Size::default().h, 0);
    }

    #[test]
    fn size_eq_bug_verbatim() {
        // BUG оригинала: Size::== сравнивает w дважды, h игнорируется.
        assert!(Size::new(10, 20) == Size::new(10, 999));
        assert!(Size::new(10, 20) != Size::new(11, 20));
        assert!(Size::new(10, 20) == Size::new(10, 20));
    }

    #[test]
    fn rect_is_inside() {
        let outer = Rect::new(0, 0, 100, 100);
        assert!(outer.IsInside(&Rect::new(10, 10, 10, 10)));
        assert!(outer.is_inside(&outer));
        assert!(!Rect::new(10, 10, 10, 10).IsInside(&outer));
        assert!(!outer.IsInside(&Rect::new(90, 10, 20, 10)));
        assert!(!outer.IsInside(&Rect::new(-1, 10, 10, 10)));
        let r = Rect::from_point_size(Point::new(1, 2), Size::new(3, 4));
        assert_eq!((r.pt.x, r.pt.y, r.sz.w, r.sz.h), (1, 2, 3, 4));
        let r2: Rect = (Point::new(1, 2), Size::new(3, 4)).into();
        assert_eq!((r2.pt.x, r2.sz.h), (1, 4));
    }
}
