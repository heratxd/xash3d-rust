# W3-B051 — soundlib.h → Rust

Источник: `xash3d/engine/common/soundlib/soundlib.h` (135 строк).
Крейт: `w3_b051`, edition 2021, ZERO deps, только `src/lib.rs`. PASS 1: файлы, без центральных прогонов.

## API

Типы (все `#[repr(C)]`, поля/порядок как в C; рядом — C-алиас):

- `LoadwavfmtS` / `loadwavfmt_t` — `formatstring`, `ext`, `loadfunc: Option<LoadFunc>`
- `StreamfmtS` / `streamfmt_t` — `formatstring`, `ext`, `openfunc`/`readfunc`/`setposfunc`/`getposfunc`/`freefunc` (`Option<…>`)
- `SndlibS` / `sndlib_t` — `loadformats`, `streamformat`, `type_`, `rate`, `width`, `channels`, `loopstart`, `samples: uint`, `flags: uint`, `size: usize`, `wav: *mut byte`, `tempbuffer: *mut byte`, `cmd_flags`; есть `SndlibS::ZERO`
- `StreamS` / `stream_t` — `format`, `file: *mut file_t`, `width`, `rate`, `channels`, `type_`, `size: usize`, `pos`, `ptr: *mut c_void`, `temp: [c_char; OUTBUF_SIZE]`, `buffsize`, `timejump: qboolean`
- `WavehdrT` / `wavehdr_t` — `riff_id`, `rLen`, `wave_id`, `fmt_id`, `pcm_header_len`, `wFormatTag`, `nChannels`, `nSamplesPerSec`, `nAvgBytesPerSec`, `nBlockAlign`, `nBitsPerSample`
- `ChunkhdrT` / `chunkhdr_t` — `data_id`, `dLen`

Колбэки (алиасы на `unsafe extern "C" fn`, в таблицах обёрнуты в `Option<…>`; SAFETY — в doc-комментариях алиасов):

- `LoadFunc`, `StreamOpenFunc`, `StreamReadFunc`, `StreamSetPosFunc`, `StreamGetPosFunc`, `StreamFreeFunc`

Константы:

- `OUTBUF_SIZE = 8192`
- `RIFFHEADER` / `WAVEHEADER` / `FORMHEADER` / `DATAHEADER` (`c_int`, значения как в C-макросах; LE-раскладка = `"RIFF"`/`"WAVE"`/`"fmt "`/`"data"` — проверяется тестами)

Extern (декларации, без реализаций):

- `static mut sound: sndlib_t`
- 12 функций: `Sound_LoadWAV`, `Sound_LoadMPG`, `Stream_OpenWAV`, `Stream_ReadWAV`, `Stream_SetPosWAV`, `Stream_GetPosWAV`, `Stream_FreeWAV`, `Stream_OpenMPG`, `Stream_ReadMPG`, `Stream_SetPosMPG`, `Stream_GetPosMPG`, `Stream_FreeMPG`

Примечание: C-поле `type` → Rust `type_` (keyword `type`).

## NEEDS (dedup)

Локальные зеркала в `deps` (при слиянии заменить каноническими):

- `byte = u8` (xash3d_types.h), `qboolean = c_int` (xash3d_types.h: `enum {false,true}` / C++ `int`), `uint = c_uint` (common.h) + `QFALSE`/`QTRUE`
- `file_t`/`FileS` — непрозрачный (`struct file_s`, filesystem.h); здесь нужен только указатель в `StreamS.file`

Реализации (`sound`, `Sound_*`, `Stream_*`) живут в .c soundlib — другие батчи; здесь только extern-объявления.

`size_t` → `usize`, `short` → `c_short`, `int` → `c_int`, `char` → `c_char`, `void*` → `*mut c_void`, `const char*` → `*const c_char`.
