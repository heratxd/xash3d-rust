//! Порт `xash3d/engine/client/s_stub.c` (158 строк) — null-sound-backend.
//!
//! В C файл компилируется только при `#ifndef XASH_DEDICATED` и
//! `#if XASH_SOUND == SOUND_NULL`. Все 8 функций — no-op заглушки, кроме
//! лёгкой арифметики в [`snddma_get_soundtime`] и очистки в
//! [`snddma_shutdown`]; семантика и возвращаемые значения — как в C.
//!
//! Глобальное состояние C (`dma_t dma`, extern `paintedtime`, статики
//! `buffers`/`oldsamplepos` внутри `SNDDMA_GetSoundtime`) свёрнуто в
//! [`NullSoundState`], который функции принимают явно. Внешние вызовы
//! движка (`Msg`, `Con_Printf`, `Z_Free`/`Mem_Free`, `S_StopAllSounds`)
//! вынесены в локальный трейт [`NullSoundHooks`] с пустыми дефолтами;
//! настоящий движок подключается интегратором (см. NEEDS в SUMMARY.md).
//!
//! Типы из `sound.h` — локальные минимальные копии, помечены `dedup`.

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;

// ---- dep: byte / qboolean (integrator: dedup) ----

/// C: `typedef unsigned char byte;` (`common/xash3d_types.h:4`, dedup).
pub type byte = u8;

/// C: `typedef enum { false, true } qboolean;` (`common/xash3d_types.h:20`,
/// dedup). В C это int-enum размером 4 байта — поэтому `i32`, не `bool`
/// (иначе [`dma_t`] разойдётся по layout).
pub type qboolean = i32;

/// C: `false` (0) из enum `qboolean`.
pub const FALSE: qboolean = 0;
/// C: `true` (1) из enum `qboolean`.
pub const TRUE: qboolean = 1;

// ---- dep: snd_format_t (integrator: dedup, sound.h:130) ----

/// C: `typedef struct snd_format_s { unsigned int speed; unsigned int
/// width; unsigned int channels; } snd_format_t;` (dedup, локальная копия).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct snd_format_s {
    pub speed: u32,
    pub width: u32,
    pub channels: u32,
}

/// C: `snd_format_t`
pub type snd_format_t = snd_format_s;

// ---- dep: dma_t (integrator: dedup, sound.h:137) ----

/// C: `typedef struct { int samples; int samplepos; int sampleframes;
/// byte *buffer; qboolean initialized; snd_format_t format; } dma_t;`
/// (dedup, локальная минимальная копия — все поля, что нужны файлу).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct dma_t {
    /// Mono samples in buffer.
    pub samples: i32,
    /// In mono samples.
    pub samplepos: i32,
    pub sampleframes: i32,
    /// Nullable; в null-бэкенде всегда NULL, если не выставлен извне.
    pub buffer: *mut byte,
    /// Sound engine is active.
    pub initialized: qboolean,
    pub format: snd_format_t,
}

impl Default for dma_t {
    fn default() -> Self {
        dma_t {
            samples: 0,
            samplepos: 0,
            sampleframes: 0,
            buffer: std::ptr::null_mut(),
            initialized: FALSE,
            format: snd_format_t::default(),
        }
    }
}

// ---- consts (s_stub.c:23-24) ----

/// C: `#define SAMPLE_16BIT_SHIFT 1` (в файле не используется).
pub const SAMPLE_16BIT_SHIFT: i32 = 1;
/// C: `#define SECONDARY_BUFFER_SIZE 0x10000` (в файле не используется).
pub const SECONDARY_BUFFER_SIZE: i32 = 0x10000;

// ---- exact log strings (s_stub.c:50,139,155) ----

/// C: `Msg( "Audio is not enabled\n" );` в `SNDDMA_Init`.
pub const MSG_AUDIO_NOT_ENABLED: &str = "Audio is not enabled\n";
/// C: `Con_Printf("Shutting down audio.\n");` в `SNDDMA_Shutdown`.
pub const MSG_SHUTTING_DOWN_AUDIO: &str = "Shutting down audio.\n";
/// C: `Msg( "Audio: No sound backend!\n" );` в `S_PrintDeviceName`.
pub const MSG_NO_SOUND_BACKEND: &str = "Audio: No sound backend!\n";

// ---- hooks (dedup: внешние вызовы движка) ----

/// Внешние вызовы движка, нужные этому файлу. Дефолты — пустые no-op:
/// null-бэкенд по определению ничего не играет; интегратор подставляет
/// настоящие `Msg`/`Con_Printf`/`Mem_Free`/`S_StopAllSounds`.
pub trait NullSoundHooks {
    /// C: `Msg(...)` (`engine/common/system.h:138`).
    fn msg(&self, _text: &str) {}
    /// C: `Con_Printf(...)`.
    fn con_printf(&self, _text: &str) {}
    /// C: `Z_Free(ptr)` = `if( ptr ) Mem_Free( ptr )` (`common.h:860`).
    /// Вызывается только для ненулевого указателя (проверка — у вызывающего,
    /// как в C); реализация обязана не паниковать на чужой памяти вызывающего.
    fn z_free(&self, _ptr: *mut byte) {}
    /// C: `S_StopAllSounds()` (`sound.h:309`, тело — `s_main.c`).
    fn stop_all_sounds(&self) {}
}

/// Пустые дефолтные хуки: `()` ничего не логирует и не освобождает.
impl NullSoundHooks for () {}

// ---- state: C-глобалы файла + extern paintedtime ----

/// Состояние null-бэкенда: C-глобал `dma` (s_stub.c:33), extern
/// `paintedtime` (sound.h:243, владелец — `s_main.c`) и статики
/// `buffers`/`oldsamplepos` из тела `SNDDMA_GetSoundtime` (s_stub.c:77).
#[derive(Debug, Clone, Copy)]
pub struct NullSoundState {
    /// C: `dma_t dma;`
    pub dma: dma_t,
    /// C: `extern int paintedtime;`
    pub paintedtime: i32,
    /// C: `static int buffers;` внутри `SNDDMA_GetSoundtime`.
    pub buffers: i32,
    /// C: `static int oldsamplepos;` внутри `SNDDMA_GetSoundtime`.
    pub oldsamplepos: i32,
}

impl Default for NullSoundState {
    fn default() -> Self {
        NullSoundState {
            dma: dma_t::default(),
            paintedtime: 0,
            buffers: 0,
            oldsamplepos: 0,
        }
    }
}

// ---- ported functions (s_stub.c) ----

/// C: `void S_Activate( qboolean active ) { }` (s_stub.c:35) — пустое тело,
/// аргумент игнорируется.
pub fn s_activate(_active: qboolean) {}

/// C: `qboolean SNDDMA_Init( void *hInst )` (s_stub.c:48) — печатает
/// `"Audio is not enabled\n"` и возвращает `false`; `hInst` не используется,
/// `dma` не трогается.
pub fn snddma_init<H: NullSoundHooks>(hooks: &H, _hinst: *mut c_void) -> qboolean {
    hooks.msg(MSG_AUDIO_NOT_ENABLED);
    FALSE
}

/// C: `int SNDDMA_GetDMAPos( void )` (s_stub.c:63) — `return dma.samplepos;`
pub fn snddma_get_dmapos(state: &NullSoundState) -> i32 {
    state.dma.samplepos
}

/// C: `int SNDDMA_GetSoundtime( void )` (s_stub.c:75) — как в оригинале:
/// `fullsamples = dma.samples / 2`; при wrap (`samplepos < oldsamplepos`)
/// `buffers++`, а если `paintedtime > 0x40000000` — сброс `buffers = 0`,
/// `paintedtime = fullsamples` и `S_StopAllSounds()`; возврат
/// `buffers * fullsamples + samplepos / 2`. Арифметика — wrapping
/// (в C переполнение `int` — UB; здесь поведение определено).
pub fn snddma_get_soundtime<H: NullSoundHooks>(state: &mut NullSoundState, hooks: &H) -> i32 {
    let fullsamples = state.dma.samples / 2;

    // it is possible to miscount buffers
    // if it has wrapped twice between
    // calls to S_Update.  Oh well.
    let samplepos = snddma_get_dmapos(state);

    if samplepos < state.oldsamplepos {
        state.buffers = state.buffers.wrapping_add(1); // buffer wrapped

        if state.paintedtime > 0x4000_0000 {
            // time to chop things off to avoid 32 bit limits
            state.buffers = 0;
            state.paintedtime = fullsamples;
            hooks.stop_all_sounds();
        }
    }

    state.oldsamplepos = samplepos;

    state.buffers.wrapping_mul(fullsamples).wrapping_add(samplepos / 2)
}

/// C: `void SNDDMA_BeginPainting( void ) { }` (s_stub.c:112) — пустое тело.
pub fn snddma_begin_painting() {}

/// C: `void SNDDMA_Submit( void ) { }` (s_stub.c:125) — пустое тело.
pub fn snddma_submit() {}

/// C: `void SNDDMA_Shutdown( void )` (s_stub.c:137) — `Con_Printf(...)`,
/// `dma.initialized = false`, и если `dma.buffer` ненулевой —
/// `Z_Free(dma.buffer); dma.buffer = NULL;`
pub fn snddma_shutdown<H: NullSoundHooks>(state: &mut NullSoundState, hooks: &H) {
    hooks.con_printf(MSG_SHUTTING_DOWN_AUDIO);
    state.dma.initialized = FALSE;

    if !state.dma.buffer.is_null() {
        hooks.z_free(state.dma.buffer);
        state.dma.buffer = std::ptr::null_mut();
    }
}

/// C: `void S_PrintDeviceName( void )` (s_stub.c:153) —
/// `Msg( "Audio: No sound backend!\n" );`
pub fn s_print_device_name<H: NullSoundHooks>(hooks: &H) {
    hooks.msg(MSG_NO_SOUND_BACKEND);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::mem::{align_of, offset_of, size_of};

    #[derive(Default)]
    struct FakeHooks {
        msgs: RefCell<Vec<String>>,
        cons: RefCell<Vec<String>>,
        freed: RefCell<Vec<usize>>,
        stops: RefCell<i32>,
    }

    impl NullSoundHooks for FakeHooks {
        fn msg(&self, text: &str) {
            self.msgs.borrow_mut().push(text.to_owned());
        }
        fn con_printf(&self, text: &str) {
            self.cons.borrow_mut().push(text.to_owned());
        }
        fn z_free(&self, ptr: *mut byte) {
            self.freed.borrow_mut().push(ptr as usize);
        }
        fn stop_all_sounds(&self) {
            *self.stops.borrow_mut() += 1;
        }
    }

    #[test]
    fn consts_match_c() {
        assert_eq!(SAMPLE_16BIT_SHIFT, 1);
        assert_eq!(SECONDARY_BUFFER_SIZE, 0x10000);
        assert_eq!(FALSE, 0);
        assert_eq!(TRUE, 1);
        assert_eq!(MSG_AUDIO_NOT_ENABLED, "Audio is not enabled\n");
        assert_eq!(MSG_SHUTTING_DOWN_AUDIO, "Shutting down audio.\n");
        assert_eq!(MSG_NO_SOUND_BACKEND, "Audio: No sound backend!\n");
    }

    #[test]
    fn dma_layout_and_default() {
        // dma_t (sound.h:137) на x86_64: samples@0 samplepos@4
        // sampleframes@8 buffer@16 initialized@24 format@28, size 40.
        assert_eq!(offset_of!(dma_t, samples), 0);
        assert_eq!(offset_of!(dma_t, samplepos), 4);
        assert_eq!(offset_of!(dma_t, sampleframes), 8);
        assert_eq!(offset_of!(dma_t, buffer), 16);
        assert_eq!(offset_of!(dma_t, initialized), 24);
        assert_eq!(offset_of!(dma_t, format), 28);
        assert_eq!(size_of::<dma_t>(), 40);
        assert_eq!(align_of::<dma_t>(), 8);
        assert_eq!(size_of::<qboolean>(), 4);

        let d = dma_t::default();
        assert_eq!((d.samples, d.samplepos, d.sampleframes, d.initialized), (0, 0, 0, FALSE));
        assert!(d.buffer.is_null());
        assert_eq!(d.format, snd_format_t::default());
    }

    #[test]
    fn init_returns_false_and_only_logs() {
        let hooks = FakeHooks::default();
        let rc = snddma_init(&hooks, std::ptr::null_mut());
        assert_eq!(rc, FALSE);
        assert_eq!(hooks.msgs.borrow().as_slice(), ["Audio is not enabled\n"]);
        assert!(hooks.cons.borrow().is_empty());
    }

    #[test]
    fn activate_begin_submit_are_noop() {
        // Тела пустые в C — просто вызываем, компиляция и есть проверка.
        s_activate(TRUE);
        s_activate(FALSE);
        snddma_begin_painting();
        snddma_submit();
    }

    #[test]
    fn get_dmapos_returns_samplepos() {
        let mut st = NullSoundState::default();
        assert_eq!(snddma_get_dmapos(&st), 0);
        st.dma.samplepos = 12345;
        assert_eq!(snddma_get_dmapos(&st), 12345);
    }

    #[test]
    fn get_soundtime_no_wrap_then_wrap() {
        let hooks = FakeHooks::default();
        let mut st = NullSoundState::default();
        st.dma.samples = 100; // fullsamples = 50

        st.dma.samplepos = 20;
        // buffers=0, samplepos(20) >= old(0): 0*50 + 20/2 = 10
        assert_eq!(snddma_get_soundtime(&mut st, &hooks), 10);
        assert_eq!(st.oldsamplepos, 20);
        assert_eq!(*hooks.stops.borrow(), 0);

        st.dma.samplepos = 10;
        // wrap: buffers=1 -> 1*50 + 10/2 = 55
        assert_eq!(snddma_get_soundtime(&mut st, &hooks), 55);
        assert_eq!(st.buffers, 1);
        assert_eq!(st.oldsamplepos, 10);

        st.dma.samplepos = 30;
        // без wrap: 1*50 + 30/2 = 65
        assert_eq!(snddma_get_soundtime(&mut st, &hooks), 65);
    }

    #[test]
    fn get_soundtime_wrap_over_paintedtime_resets_and_stops() {
        let hooks = FakeHooks::default();
        let mut st = NullSoundState::default();
        st.dma.samples = 100; // fullsamples = 50
        st.dma.samplepos = 8;
        st.oldsamplepos = 40; // samplepos < old -> wrap
        st.buffers = 7;
        st.paintedtime = 0x4000_0001; // > 0x40000000

        // buffers сброшен в 0, paintedtime = fullsamples, S_StopAllSounds()
        // один раз; возврат: 0*50 + 8/2 = 4
        assert_eq!(snddma_get_soundtime(&mut st, &hooks), 4);
        assert_eq!(st.buffers, 0);
        assert_eq!(st.paintedtime, 50);
        assert_eq!(st.oldsamplepos, 8);
        assert_eq!(*hooks.stops.borrow(), 1);
    }

    #[test]
    fn get_soundtime_paintedtime_at_threshold_does_not_reset() {
        let hooks = FakeHooks::default();
        let mut st = NullSoundState::default();
        st.dma.samples = 100;
        st.dma.samplepos = 8;
        st.oldsamplepos = 40;
        st.paintedtime = 0x4000_0000; // ровно порог: условие C — строго >

        // wrap без сброса: buffers=1 -> 1*50 + 4 = 54
        assert_eq!(snddma_get_soundtime(&mut st, &hooks), 54);
        assert_eq!(st.paintedtime, 0x4000_0000);
        assert_eq!(*hooks.stops.borrow(), 0);
    }

    #[test]
    fn shutdown_frees_buffer_and_clears_initialized() {
        let hooks = FakeHooks::default();
        let mut st = NullSoundState::default();
        let mut byte0: byte = 0xAB;
        st.dma.buffer = &mut byte0;
        st.dma.initialized = TRUE;

        snddma_shutdown(&mut st, &hooks);

        assert_eq!(hooks.cons.borrow().as_slice(), ["Shutting down audio.\n"]);
        assert_eq!(st.dma.initialized, FALSE);
        assert_eq!(hooks.freed.borrow().as_slice(), [&mut byte0 as *mut byte as usize]);
        assert!(st.dma.buffer.is_null());
    }

    #[test]
    fn shutdown_without_buffer_does_not_free() {
        let hooks = FakeHooks::default();
        let mut st = NullSoundState::default();
        st.dma.initialized = TRUE;

        snddma_shutdown(&mut st, &hooks);

        assert_eq!(hooks.cons.borrow().as_slice(), ["Shutting down audio.\n"]);
        assert_eq!(st.dma.initialized, FALSE);
        assert!(hooks.freed.borrow().is_empty());
        assert!(st.dma.buffer.is_null());
    }

    #[test]
    fn print_device_name_logs_exact_text() {
        let hooks = FakeHooks::default();
        s_print_device_name(&hooks);
        assert_eq!(hooks.msgs.borrow().as_slice(), ["Audio: No sound backend!\n"]);
    }

    #[test]
    fn default_hooks_are_noop_and_init_still_false() {
        // Дефолтные реализации трейта ничего не делают (null-бэкенд).
        let rc = snddma_init(&(), std::ptr::null_mut());
        assert_eq!(rc, FALSE);
        s_print_device_name(&());
    }
}
