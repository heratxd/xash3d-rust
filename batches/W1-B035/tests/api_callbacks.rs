//! Интеграционный тест: поля `cldll_func_t` присваиваются и вызываются
//! через публичный API; порядок полей (offset последнего) — как в C.

use std::sync::atomic::{AtomicI32, Ordering};

use w1_b035::{cldll_func_t, qboolean};

static REDRAW_SUM: AtomicI32 = AtomicI32::new(0);
static FRAMES: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn fake_redraw(t: f32, intermission: i32) -> i32 {
    REDRAW_SUM.fetch_add(t as i32 + intermission, Ordering::SeqCst);
    1
}

unsafe extern "C" fn fake_frame(_t: f64) {
    FRAMES.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn fields_assignable_and_callable_via_public_api() {
    let mut api = cldll_func_t::default();
    assert!(api.pfnRedraw.is_none() && api.pfnFrame.is_none());

    api.pfnRedraw = Some(fake_redraw);
    api.pfnFrame = Some(fake_frame);
    unsafe extern "C" fn fake_voice(_e: i32, _talk: qboolean) {}
    api.pfnVoiceStatus = Some(fake_voice);

    // SAFETY: заглушки выше не разыменовывают указатели и безопасны.
    unsafe {
        assert_eq!(api.pfnRedraw.unwrap()(2.0, 3), 1);
        api.pfnFrame.unwrap()(1.0);
        api.pfnFrame.unwrap()(2.0);
    }
    assert_eq!(REDRAW_SUM.load(Ordering::SeqCst), 5);
    assert_eq!(FRAMES.load(Ordering::SeqCst), 2);
}

#[test]
fn last_field_offset_matches_field_count() {
    // 48 полей-указателей: последнее (pfnLookEvent) — индекс 47.
    let w = std::mem::size_of::<*mut u8>();
    assert_eq!(
        std::mem::offset_of!(cldll_func_t, pfnLookEvent),
        47 * w
    );
    assert_eq!(std::mem::size_of::<cldll_func_t>(), 48 * w);
}
