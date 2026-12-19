# W3-B034 — s_stub.c (null-sound-backend) → Rust (PASS 1)

Источник: `xash3d/engine/client/s_stub.c` (158 строк). Крейт: `w3_b034`, edition 2021, ZERO deps, `src/lib.rs`.
В C файл компилируется только при `#ifndef XASH_DEDICATED && XASH_SOUND == SOUND_NULL` (строки 17–19).

## API (портировано точно, 8 функций как в C)

| C (s_stub.c) | Rust | Семантика |
|---|---|---|
| `S_Activate(qboolean)` :35 | `s_activate(qboolean)` | пустое тело, аргумент игнор. |
| `SNDDMA_Init(void*) -> qboolean` :48 | `snddma_init<H>(hooks, hinst) -> qboolean` | `Msg("Audio is not enabled\n")`, возврат `FALSE`; `dma` не трогается |
| `SNDDMA_GetDMAPos() -> int` :63 | `snddma_get_dmapos(state) -> i32` | `dma.samplepos` |
| `SNDDMA_GetSoundtime() -> int` :75 | `snddma_get_soundtime<H>(state, hooks) -> i32` | wrap-счётчик: `buffers*fullsamples + samplepos/2`; при `paintedtime > 0x40000000` — сброс + `S_StopAllSounds()` один раз |
| `SNDDMA_BeginPainting()` :112 | `snddma_begin_painting()` | no-op |
| `SNDDMA_Submit()` :125 | `snddma_submit()` | no-op |
| `SNDDMA_Shutdown()` :137 | `snddma_shutdown<H>(state, hooks)` | `Con_Printf("Shutting down audio.\n")`, `initialized=FALSE`, non-null `buffer` → `z_free` + NULL |
| `S_PrintDeviceName()` :153 | `s_print_device_name<H>(hooks)` | `Msg("Audio: No sound backend!\n")` |

Константы: `SAMPLE_16BIT_SHIFT=1`, `SECONDARY_BUFFER_SIZE=0x10000` (в файле не используются),
точные строки логов — `MSG_AUDIO_NOT_ENABLED` / `MSG_SHUTTING_DOWN_AUDIO` / `MSG_NO_SOUND_BACKEND` (с `\n`).

## Типы (локальные, `integrator: dedup`)

- `byte=u8`, `qboolean=i32` + `FALSE=0`/`TRUE=1` — из `common/xash3d_types.h:4,20` (qboolean int-enum, размер важен для layout).
- `snd_format_s`/`snd_format_t` (`sound.h:130`) и `dma_t` (`sound.h:137`: samples/samplepos/sampleframes/`buffer:*mut byte`/`initialized:qboolean`/format; x86_64 size 40, align 8, офицеты в тестах).
- `NullSoundState` — свёртка C-глобалок: `dma` (s_stub.c:33), extern `paintedtime` (sound.h:243), статики `buffers`/`oldsamplepos` (s_stub.c:77).
- `NullSoundHooks` — dedup-трейт внешних вызовов: `msg` (Msg), `con_printf` (Con_Printf), `z_free` (Z_Free→Mem_Free, только non-null), `stop_all_sounds` (S_StopAllSounds); дефолты пустые, `impl for ()` есть.

## NEEDS

- Подключить реальные хуки: `Msg`/`Con_Printf` (`system.h`), `Mem_Free` (Z_Free, `common.h:860`), `S_StopAllSounds` (`s_main.c`); дефолтные пустые — заглушка до интегратора.
- Глобалы: заменить `NullSoundState` на настоящие `dma`/`paintedtime` движка + module-static `buffers`/`oldsamplepos`; при необходимости — синхронизация (в C plain globals).
- Dedup: свернуть локальные `byte`/`qboolean`/`snd_format_t`/`dma_t` с каноническими определениями главного крейта.
- Переполнение в `snddma_get_soundtime`: в C — UB на `int`; здесь `wrapping_*` (для null-бэкенда недостижимо при нулевом `dma`).
- Условие сборки файла (`XASH_DEDICATED`/`SOUND_NULL`) — на совести интегратора (cfg/feature).

Проверка: PASS 1 — файлы только записаны; `cargo test` гоняет оркестратор (12 unit-тестов в `src/lib.rs`).
