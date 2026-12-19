//! Интеграционные тесты публичного API `w1_b008` (`demo_api.h`).

use std::mem::{offset_of, size_of};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use w1_b008::{demo_api_s, demo_api_t};

unsafe extern "C" fn yes() -> i32 {
    1
}

static CALLS: AtomicU32 = AtomicU32::new(0);
static LAST_SIZE: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" fn record_write(size: i32, _buffer: *mut u8) {
    CALLS.fetch_add(1, Ordering::SeqCst);
    LAST_SIZE.store(size, Ordering::SeqCst);
}

#[test]
fn public_shape() {
    let api = demo_api_t::default();
    assert!(api.IsRecording.is_none());
    assert!(api.IsPlayingback.is_none());
    assert!(api.IsTimeDemo.is_none());
    assert!(api.WriteBuffer.is_none());

    assert_eq!(offset_of!(demo_api_s, IsRecording), 0);
    assert_eq!(offset_of!(demo_api_s, WriteBuffer), 3 * size_of::<*const ()>());
    assert_eq!(size_of::<demo_api_t>(), 4 * size_of::<*const ()>());

    // Имя с сохранённым C-написанием доступно как поле именно так:
    let api2 = demo_api_t {
        IsRecording: Some(yes),
        IsPlayingback: Some(yes),
        IsTimeDemo: None,
        WriteBuffer: Some(record_write),
    };
    // SAFETY: поля `Some` выше; `buf` — валидные 42 байта для `record_write`.
    unsafe {
        assert_eq!((api2.IsRecording.unwrap())(), 1);
        assert_eq!((api2.IsPlayingback.unwrap())(), 1);
        assert!(api2.IsTimeDemo.is_none());
        let mut buf = [0u8; 42];
        (api2.WriteBuffer.unwrap())(42, buf.as_mut_ptr());
    }
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(LAST_SIZE.load(Ordering::SeqCst), 42);
}
