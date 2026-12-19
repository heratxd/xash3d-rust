//! Порт `xash3d/mainui/Scissor.cpp` + `Scissor.h` (UI scissor stack).
//!
//! Реальная clip-математика оригинала: каждый новый rect обрезается только
//! предыдущим (`CropByPreviousScissors`), т.к. предыдущий сам уже обрезан
//! своим предшественником на момент своего push.
//!
//! GL-вызовы движка (`EngFuncs::PIC_EnableScissor` / `PIC_DisableScissor`)
//! и `Con_DPrintf` вынесены в локальный трейт [`ScissorBackend`].

/// `MAX_SCISSORS` из Scissor.cpp.
pub const MAX_SCISSORS: usize = 16;

// ---------------------------------------------------------------------------
// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Coord.h/Primitive.h):
// локальные `ZERO`/`new` идентичны каноническим.
pub use xtypes::{Point, Size};

// ---------------------------------------------------------------------------
// Backend: EngFuncs::PIC_EnableScissor / PIC_DisableScissor + Con_DPrintf.
// ---------------------------------------------------------------------------

/// Локальный трейт GL-окружения движка (stub-интерфейс интеграции).
pub trait ScissorBackend {
    /// `EngFuncs::PIC_EnableScissor(x, y, w, h)`.
    fn enable_scissor(&mut self, x: i32, y: i32, w: i32, h: i32);
    /// `EngFuncs::PIC_DisableScissor()`.
    fn disable_scissor(&mut self);
    /// `Con_DPrintf(...)`. По умолчанию — no-op (лог теряется, как dedup).
    fn log(&mut self, _message: &str) {}
}

/// Пустой backend: только clip-математика стека, без GL и логов.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopScissorBackend;

impl ScissorBackend for NoopScissorBackend {
    fn enable_scissor(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn disable_scissor(&mut self) {}
}

// ---------------------------------------------------------------------------
// Clip math
// ---------------------------------------------------------------------------

/// `CropByPreviousScissors(pt, sz, x, y, w, h)` — дословный порт:
/// пересечение rect `(x, y, w, h)` с окном `(pt, sz)`.
///
/// Quirk оригинала сохранён: если rect целиком слева/выше окна (или справа/
/// ниже), `w`/`h` на выходе становятся отрицательными (clamp к 0 нет).
/// Арифметика — wrapping `i32`, как в C.
pub fn crop_by_previous_scissors(pt: Point, sz: Size, x: &mut i32, y: &mut i32, w: &mut i32, h: &mut i32) {
    let in_right = pt.x.wrapping_add(sz.w);
    let in_bottom = pt.y.wrapping_add(sz.h);

    let mut out_left = *x;
    let mut out_right = x.wrapping_add(*w);
    let mut out_top = *y;
    let mut out_bottom = y.wrapping_add(*h);

    if out_left < pt.x {
        out_left = pt.x;
    }
    if out_top < pt.y {
        out_top = pt.y;
    }
    if out_right > in_right {
        out_right = in_right;
    }
    if out_bottom > in_bottom {
        out_bottom = in_bottom;
    }

    *x = out_left;
    *y = out_top;
    *w = out_right.wrapping_sub(out_left);
    *h = out_bottom.wrapping_sub(out_top);
}

// ---------------------------------------------------------------------------
// Состояние стека (в C — глобальный `static CScissorState scissor`)
// ---------------------------------------------------------------------------

/// `class CScissorState`: глубина + стеки координат/размеров.
#[derive(Clone, Copy, Debug)]
pub struct ScissorState {
    depth: i32,
    coord_stack: [Point; MAX_SCISSORS],
    size_stack: [Size; MAX_SCISSORS],
}

impl Default for ScissorState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScissorState {
    pub const fn new() -> Self {
        Self {
            depth: 0,
            coord_stack: [Point::ZERO; MAX_SCISSORS],
            size_stack: [Size::ZERO; MAX_SCISSORS],
        }
    }

    /// Текущая глубина стека (`iDepth`).
    pub const fn depth(&self) -> i32 {
        self.depth
    }

    pub const fn coord_stack(&self) -> &[Point; MAX_SCISSORS] {
        &self.coord_stack
    }

    pub const fn size_stack(&self) -> &[Size; MAX_SCISSORS] {
        &self.size_stack
    }

    /// Верх стека (предыдущий активный scissor), если стек не пуст.
    pub fn top(&self) -> Option<(Point, Size)> {
        if self.depth > 0 {
            let i = (self.depth - 1) as usize;
            Some((self.coord_stack[i], self.size_stack[i]))
        } else {
            None
        }
    }

    /// `UI::Scissor::PushScissor(x, y, w, h)`.
    ///
    /// Возвращает `false` при переполнении стека (в C — `void` + `Con_DPrintf`,
    /// здесь дополнительно `backend.log` с тем же текстом) и ничего не делает.
    pub fn push_scissor<B: ScissorBackend>(
        &mut self,
        backend: &mut B,
        mut x: i32,
        mut y: i32,
        mut w: i32,
        mut h: i32,
    ) -> bool {
        if self.depth + 1 > MAX_SCISSORS as i32 {
            backend.log("UI::PushScissor: Scissor stack limit exceeded");
            return false;
        }

        // have active scissors. Disable current
        if self.depth > 0 {
            backend.disable_scissor();
            let i = (self.depth - 1) as usize;
            crop_by_previous_scissors(self.coord_stack[i], self.size_stack[i], &mut x, &mut y, &mut w, &mut h);
        }

        let i = self.depth as usize;
        self.coord_stack[i] = Point::new(x, y);
        self.size_stack[i] = Size::new(w, h);

        backend.enable_scissor(x, y, w, h);
        self.depth += 1;
        true
    }

    /// `UI::Scissor::PushScissor(Point, Size)` (inline в Scissor.h).
    pub fn push_scissor_point<B: ScissorBackend>(&mut self, backend: &mut B, pt: Point, sz: Size) -> bool {
        self.push_scissor(backend, pt.x, pt.y, sz.w, sz.h)
    }

    /// `UI::Scissor::PopScissor()`.
    ///
    /// Возвращает `false` на пустом стеке (в C — `void` + `Con_DPrintf`).
    pub fn pop_scissor<B: ScissorBackend>(&mut self, backend: &mut B) -> bool {
        if self.depth <= 0 {
            backend.log("UI::PopScissor: no stack");
            return false;
        }

        backend.disable_scissor();
        self.depth -= 1;

        if self.depth > 0 {
            let i = (self.depth - 1) as usize;
            let pt = self.coord_stack[i];
            let sz = self.size_stack[i];
            backend.enable_scissor(pt.x, pt.y, sz.w, sz.h);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий backend: фиксирует порядок и аргументы GL-вызовов.
    #[derive(Default)]
    struct Rec {
        events: Vec<String>,
    }

    impl ScissorBackend for Rec {
        fn enable_scissor(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.events.push(format!("enable({x},{y},{w},{h})"));
        }
        fn disable_scissor(&mut self) {
            self.events.push("disable".to_string());
        }
        fn log(&mut self, message: &str) {
            self.events.push(format!("log({message})"));
        }
    }

    fn crop(pt: Point, sz: Size, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
        let (mut x, mut y, mut w, mut h) = (x, y, w, h);
        crop_by_previous_scissors(pt, sz, &mut x, &mut y, &mut w, &mut h);
        (x, y, w, h)
    }

    #[test]
    fn crop_inside_unchanged() {
        assert_eq!(crop(Point::new(10, 10), Size::new(100, 100), 20, 30, 40, 50), (20, 30, 40, 50));
        // rect точно совпадает с окном
        assert_eq!(crop(Point::new(10, 10), Size::new(100, 100), 10, 10, 100, 100), (10, 10, 100, 100));
    }

    #[test]
    fn crop_clips_all_sides() {
        // слева+сверху
        assert_eq!(crop(Point::new(10, 10), Size::new(100, 100), 0, 0, 50, 50), (10, 10, 40, 40));
        // справа+снизу
        assert_eq!(crop(Point::new(10, 10), Size::new(100, 100), 80, 80, 50, 50), (80, 80, 30, 30));
        // шире окна с обеих сторон
        assert_eq!(crop(Point::new(10, 10), Size::new(100, 100), -50, -50, 300, 300), (10, 10, 100, 100));
        // узкая полоска внутри
        assert_eq!(crop(Point::new(10, 10), Size::new(100, 100), 0, 50, 200, 10), (10, 50, 100, 10));
    }

    #[test]
    fn crop_disjoint_negative_size_quirk() {
        // Полностью слева от окна: left подтягивается к pt.x, right остаётся ниже -> w < 0 (как в C).
        assert_eq!(crop(Point::new(100, 0), Size::new(50, 50), 0, 10, 40, 10), (100, 10, -60, 10));
        // Полностью справа: right клэмпится к inRight=50, left=100 -> w=50-100=-50.
        assert_eq!(crop(Point::new(0, 0), Size::new(50, 50), 100, 10, 40, 10), (100, 10, -50, 10));
    }

    #[test]
    fn push_pop_nested_sequence() {
        let mut st = ScissorState::new();
        let mut rec = Rec::default();

        assert!(st.push_scissor(&mut rec, 10, 10, 100, 100));
        assert_eq!(st.depth(), 1);
        assert_eq!(st.top(), Some((Point::new(10, 10), Size::new(100, 100))));

        // второй обрезан первым; перед этим disable текущего
        assert!(st.push_scissor(&mut rec, 0, 0, 50, 200));
        assert_eq!(st.depth(), 2);
        assert_eq!(st.top(), Some((Point::new(10, 10), Size::new(40, 100))));

        // третий обрезан уже обрезанным вторым (левый край 10, верх 10, right 50, bottom 110)
        assert!(st.push_scissor(&mut rec, 0, 0, 1000, 1000));
        assert_eq!(st.top(), Some((Point::new(10, 10), Size::new(40, 100))));

        assert!(st.pop_scissor(&mut rec)); // обратно к обрезанному второму
        assert_eq!(st.top(), Some((Point::new(10, 10), Size::new(40, 100))));
        assert!(st.pop_scissor(&mut rec)); // обратно к первому
        assert_eq!(st.top(), Some((Point::new(10, 10), Size::new(100, 100))));
        assert!(st.pop_scissor(&mut rec)); // пусто: только disable, enable нет
        assert_eq!(st.depth(), 0);
        assert_eq!(st.top(), None);

        assert_eq!(
            rec.events,
            [
                "enable(10,10,100,100)",
                "disable",
                "enable(10,10,40,100)",
                "disable",
                "enable(10,10,40,100)",
                "disable",
                "enable(10,10,40,100)",
                "disable",
                "enable(10,10,100,100)",
                "disable",
            ]
        );
    }

    #[test]
    fn push_point_size_overload_matches() {
        let mut a = ScissorState::new();
        let mut b = ScissorState::new();
        let (mut ra, mut rb) = (Rec::default(), Rec::default());
        assert!(a.push_scissor(&mut ra, 5, 6, 70, 80));
        assert!(b.push_scissor_point(&mut rb, Point::new(5, 6), Size::new(70, 80)));
        assert_eq!(a.coord_stack(), b.coord_stack());
        assert_eq!(a.size_stack(), b.size_stack());
        assert_eq!(ra.events, rb.events);
    }

    #[test]
    fn push_limit_exceeded_at_16() {
        let mut st = ScissorState::new();
        let mut rec = Rec::default();
        for _ in 0..MAX_SCISSORS {
            assert!(st.push_scissor(&mut rec, 0, 0, 10, 10));
        }
        assert_eq!(st.depth(), 16);
        let events_before = rec.events.len();
        // 17-й: только лог, GL не трогается, глубина прежняя
        assert!(!st.push_scissor(&mut rec, 1, 1, 5, 5));
        assert_eq!(st.depth(), 16);
        assert_eq!(st.top(), Some((Point::new(0, 0), Size::new(10, 10))));
        assert_eq!(&rec.events[events_before..], ["log(UI::PushScissor: Scissor stack limit exceeded)"]);
    }

    #[test]
    fn pop_empty_is_noop_with_log() {
        let mut st = ScissorState::new();
        let mut rec = Rec::default();
        assert!(!st.pop_scissor(&mut rec));
        assert_eq!(st.depth(), 0);
        assert_eq!(rec.events, ["log(UI::PopScissor: no stack)"]);
    }

    #[test]
    fn push_outside_previous_passes_negative_size_through() {
        // Faithful quirk: disjoint push -> enable_scissor получает отрицательные w/h, без clamp.
        let mut st = ScissorState::new();
        let mut rec = Rec::default();
        assert!(st.push_scissor(&mut rec, 100, 0, 50, 50));
        assert!(st.push_scissor(&mut rec, 0, 10, 40, 10));
        assert_eq!(st.top(), Some((Point::new(100, 10), Size::new(-60, 10))));
        assert_eq!(rec.events.last().unwrap(), "enable(100,10,-60,10)");
    }

    #[test]
    fn noop_backend_still_tracks_stack() {
        let mut st = ScissorState::new();
        let mut noop = NoopScissorBackend;
        assert!(st.push_scissor(&mut noop, 0, 0, 10, 10));
        assert!(st.push_scissor_point(&mut noop, Point::new(2, 2), Size::new(100, 100)));
        assert_eq!(st.top(), Some((Point::new(2, 2), Size::new(8, 8))));
        assert!(st.pop_scissor(&mut noop));
        assert_eq!(st.depth(), 1);
    }
}
