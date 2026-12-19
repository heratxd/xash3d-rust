# W3-B078 — snd_sdl.c → Rust

Порт: `xash3d/engine/platform/sdl/snd_sdl.c` (262 строки) → `src/lib.rs`, package `w3_b078`, edition 2021, ZERO deps.

## DONE (реальная логика)
- Константы: `SAMPLE_16BIT_SHIFT=1`, `SECONDARY_BUFFER_SIZE=0x10000` (в C не используется),
  `SOUND_DMA_SPEED=44100`, `AUDIO_S16LSB=0x8010`, desired samples=1024/channels=2, default samplecount `0x8000`.
- Типы (минимальные, dedup): `SndFormat` (=snd_format_t), `DmaBuffer` (=dma_t, `byte*`→`Vec<u8>`),
  `AudioSpec` (подмножество SDL_AudioSpec).
- `compute_layout` / `resolve_samplecount` / `validate_obtained` — формат/буфер как в C
  (`samples=count*channels`, `sampleframes=samples/channels`, `bytes=samples*2`; проверка format→channels, тексты ошибок C).
- `SdlSound::sound_callback` — `SDL_SoundCallback` байт-в-байт при валидном `len<=size` (no-wrap и wrap ветки, `samplepos` как в C); пустой/битый pos — безопасный no-op/нормализация вместо UB memcpy.
- `SdlSound::init` — `SNDDMA_Init`: desired-spec, open, валидация obtained, аллокация, `dma.format/sampleframes`, пауза снятия, `initialized=true`; fail-ветки через `shutdown()` как `goto fail`.
- `get_dma_pos`, `get_soundtime` (wrap счётчик `buffers`, chop при `paintedtime>0x40000000` с вызовом stop-all колбэка, `buffers*fullsamples+samplepos/2`), `begin_painting`/`submit`, `shutdown` (идемпотентный: сброс dev=0, в C stale-dev закрывался бы повторно), `print_device_name`, `activate`.
- `paintedtime` — внешний `&mut i32` (глобал C), `S_StopAllSounds` — `&mut dyn FnMut()` колбэк.

## STUB (SDL за трейтом)
- Трейт `SdlAudioBackend`: init_audio/get_error/set_env/open_audio_device/current_driver/pause_device/close_device/close_audio/was_init_audio/quit_subsystem_audio/lock_audio/unlock_audio — все SDL-вызовы файла.
- `MockSdlAudio` — готовый стаб/мок (настраиваемые init/open ошибки, obtained-spec, dev, driver; пишет calls/env/paused/lock/unlock/close/quit).
- Linux Pulse `setenv` (`PULSE_PROP_application.name=title`, `media.role=game`) — через `set_env`, только `#[cfg(target_os="linux")]`, как `#ifdef __linux__` в C.
- `Con_Printf`/`MsgDev`/`Msg` — в `SdlSound.messages: Vec<String>` (хост решает, куда печатать).
- `#ifndef __EMSCRIPTEN__` гарды в shutdown — в порте не нужны: поведение задаёт бэкенд.

## NEEDS (от оркестратора/хоста)
- Реальный SDL-бэкенд: impl `SdlAudioBackend` поверх SDL2 (или cc-обвязки, если появится dep) — в этом крейте умышленно нет.
- Интеграция с движком: глобал `dma`/`paintedtime`, cvar `s_samplecount`, `GI->title`, `S_StopAllSounds`, mixer пишет в `dma.buffer` напрямую (`pub` поле / `sound_callback` мутирует samplepos — в реальном SDL callback нужен `unsafe`/shared-state на время колбэка SDL; здесь callback — обычный метод).
- Центральный `cargo test` оркестратором (PASS 1 — только файлы).

## FIX PASS (E0502, только эта папка)
- `sound_callback` wrap-ветка: `let n_first = first.min(stream.len())` вынесен до mutable borrow `stream[..]` — убраны 3×E0502 (`*stream` mutable+immutable в индексе). Семантика байт-в-байт та же, `first`/`pos`/`wrapped` не меняются.
- Латентный баг теста `soundtime_wrap_and_chop` (никогда не запускался из-за E0502): chop в C — внутри wrap (`samplepos < oldsamplepos`), а тест ставил `samplepos=20` после `10` (не wrap → возвращал 32778). Код не тронут; в тест добавлен промежуточный вызов с `samplepos=200`, после которого `20` — настоящий wrap+chop (ожидания `10`/`painted=0x8000`/`stopped=1` сохранены).
- PASS1: `cargo test` в `batches/W3-B078` — GREEN, 12 passed / 0 failed / 0 ignored (+0 doc-tests).

## Файлы
- `Cargo.toml` (w3_b078, 2021, zero deps)
- `src/lib.rs` (686 строк incl. 12 тестов: layout/validate/init success+failures mono/callback no-wrap+wrap+empty/soundtime wrap+chop/painting/activate/shutdown)
