//! Порт `xash3d/common/demo_api.h` (27 строк) в standalone crate.
//!
//! В C это единственная структура `demo_api_s` / `demo_api_t` из четырёх
//! function-pointer полей; констант, макросов и других типов в файле нет.
//! Include guard `#ifndef DEMO_API_H` не портируется.
//!
//! SAFETY / ABI:
//! - Поля объявлены как `Option<unsafe extern "C" fn(..)>`: в C указатель
//!   может быть `NULL`, а `Option<fn>` занимает ровно один указатель
//!   (niche = null) и `None` соответствует `NULL`.
//! - Вызывающий обязан проверять `Some(..)` перед вызовом (в C — проверку
//!   на `NULL`); `unsafe extern` означает, что вызывающий также отвечает
//!   за корректность аргументов, в частности для `WriteBuffer` — что
//!   `buffer` валиден/не-null при `size > 0` и указывает как минимум на
//!   `size` байт (при отрицательном/`0` размере контракт задаёт владелец
//!   C-реализации).
//! - `#[repr(C)]` сохраняет порядок полей и размер указателя.
//! - Написание `IsPlayingback` сохранено как в C (sic, не `IsPlayback`).

#![allow(non_camel_case_types, non_snake_case)]

/// C: `typedef struct demo_api_s { ... } demo_api_t;`
///
/// SAFETY: вызывающий обязан проверить, что поле `Some(..)`, прежде чем
/// вызывать его; см. module-level SAFETY note.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct demo_api_s {
    /// C: `int (*IsRecording)( void );`
    pub IsRecording: Option<unsafe extern "C" fn() -> i32>,
    /// C: `int (*IsPlayingback)( void );` (sic: так в C)
    pub IsPlayingback: Option<unsafe extern "C" fn() -> i32>,
    /// C: `int (*IsTimeDemo)( void );`
    pub IsTimeDemo: Option<unsafe extern "C" fn() -> i32>,
    /// C: `void (*WriteBuffer)( int size, unsigned char *buffer );`
    pub WriteBuffer: Option<unsafe extern "C" fn(i32, *mut u8)>,
}

/// C: `demo_api_t` — алиас на `demo_api_s`.
pub type demo_api_t = demo_api_s;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};
    use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

    static LAST_WRITE_SIZE: AtomicI32 = AtomicI32::new(0);
    static LAST_WRITE_SUM: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn fake_is_recording() -> i32 {
        1
    }
    unsafe extern "C" fn fake_is_playingback() -> i32 {
        0
    }
    unsafe extern "C" fn fake_is_time_demo() -> i32 {
        -1
    }
    // SAFETY (test): caller passes `size` bytes readable at `buffer`.
    unsafe extern "C" fn fake_write_buffer(size: i32, buffer: *mut u8) {
        LAST_WRITE_SIZE.store(size, Ordering::SeqCst);
        if size > 0 && !buffer.is_null() {
            let mut sum = 0usize;
            for i in 0..size as usize {
                // SAFETY: per contract above.
                sum += unsafe { *buffer.add(i) } as usize;
            }
            LAST_WRITE_SUM.store(sum, Ordering::SeqCst);
            // SAFETY: same contract, writable range.
            unsafe {
                *buffer = 0xAB;
            }
        }
    }

    #[test]
    fn default_all_none() {
        let api = demo_api_t::default();
        assert!(api.IsRecording.is_none());
        assert!(api.IsPlayingback.is_none());
        assert!(api.IsTimeDemo.is_none());
        assert!(api.WriteBuffer.is_none());
    }

    #[test]
    fn field_offsets_and_size() {
        assert_eq!(offset_of!(demo_api_s, IsRecording), 0);
        assert_eq!(offset_of!(demo_api_s, IsPlayingback), size_of::<*const ()>());
        assert_eq!(offset_of!(demo_api_s, IsTimeDemo), 2 * size_of::<*const ()>());
        assert_eq!(offset_of!(demo_api_s, WriteBuffer), 3 * size_of::<*const ()>());
        assert_eq!(size_of::<demo_api_t>(), 4 * size_of::<*const ()>());
        assert_eq!(size_of::<Option<unsafe extern "C" fn() -> i32>>(), size_of::<*const ()>());
        #[cfg(target_pointer_width = "64")]
        assert_eq!(size_of::<demo_api_t>(), 32);
    }

    #[test]
    fn alias_is_same_type() {
        let a: demo_api_s = demo_api_t::default();
        let b: demo_api_t = a; // Copy: один и тот же тип под двумя именами
        let c = b;
        assert!(c.IsRecording.is_none() && a.WriteBuffer.is_none());
        assert_eq!(size_of::<demo_api_s>(), size_of::<demo_api_t>());
    }

    #[test]
    fn calls_through_some_pointers() {
        let api = demo_api_t {
            IsRecording: Some(fake_is_recording),
            IsPlayingback: Some(fake_is_playingback),
            IsTimeDemo: Some(fake_is_time_demo),
            WriteBuffer: Some(fake_write_buffer),
        };
        // SAFETY: all fields are `Some` just above.
        unsafe {
            assert_eq!((api.IsRecording.unwrap())(), 1);
            assert_eq!((api.IsPlayingback.unwrap())(), 0);
            assert_eq!((api.IsTimeDemo.unwrap())(), -1);
        }

        let mut buf: [u8; 3] = [1, 2, 3];
        // SAFETY: `buf` is 3 writable bytes, size == 3.
        unsafe {
            (api.WriteBuffer.unwrap())(3, buf.as_mut_ptr());
        }
        assert_eq!(LAST_WRITE_SIZE.load(Ordering::SeqCst), 3);
        assert_eq!(LAST_WRITE_SUM.load(Ordering::SeqCst), 6);
        assert_eq!(buf[0], 0xAB);
        assert_eq!(&buf[1..], &[2, 3]);
    }
}
