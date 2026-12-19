# W3-B033 — `xash3d/engine/client/s_stream.c` → Rust (crate `w3_b033`)

## Files
- `Cargo.toml` — package `w3_b033`, edition 2021; path-deps `w3_b061` (`../W3-B061`) и `w3_b063` (`../W3-B063`) — только для MP3 glue (см. REALIZATION).
- `src/lib.rs` — порт + `#[cfg(test)]`.
- `SUMMARY.md` — этот файл.

Источник: 409 строк; целиком под `#ifndef XASH_DEDICATED` (dedicated-сборка не моделируется — крейт всегда «клиентский» вариант).

## Сделано (реальная логика)
- **13/13 функций C** портированы как методы `SoundStreamCtx` (все глобалы файла свёрнуты в одну структуру): `s_print_background_track_state`, `s_check_lerping_state`, `s_fade_music_volume`, `s_get_music_volume`, `s_start_background_track`, `s_stop_background_track`, `s_stream_set_pause`, `s_stream_get_current_state`, `s_stream_background_track`, `s_start_streaming`, `s_stop_streaming`, `s_stream_sound_track`, `s_stream_raw_samples`.
- **Буферная логика — реальная**: гейты (dma/streaming/volume/paused/source-vs-key_dest), `s_rawend`-учёт, кламп `fileBytes` к `MAX_RAW_SAMPLES`-байтному raw-буферу, ветки loop/stop на EOF, `media/<name>` → bare `<name>` фолбэк, `'*'`-префикс = «нет трека», restore позиции через `set_pos`.
- **Ресемплер `S_StreamRawSamples` — реальный**, включая C-к quirks: `fracstep=rate/dma*256`, транкейты в `int`, ба́мп `s_rawend` к `paintedtime`, 8-битный фолбэк следующего сэмпла ровно `128`, моно дублирует left→right, лерп `a + ((b-a)*(frac&255)>>8)`.
- Константы: `SOUND_11K..44K`, `SOUND_DMA_SPEED=44100`, `MAX_RAW_SAMPLES=8192`, `MAX_STRING=256`, `OUTBUF_SIZE=8192`, `SOUND_LOOPED/SOUND_STREAM` (11 шт.).
- Типы (помечены `dedup` в коде): `byte`/`word`/`fs_offset_t`/`StreamInfo` алиасы, `PortableSamplepair`, `WavData` (`wavdata_t`), `ListenerState` (`listener_t`), `MusicFade`, `KeyDest`, `StreamState` (`stream_t`), `StreamFormat` (`streamfmt_t`), `BgTrack`, `SoundStreamCtx`, `bound_f32` (mathlib).

## REALIZATION (2026-12-14)
Было: 12 заглушек-паник в трёх декодерах (`open`/`read`/`set_pos`/`get_pos` × Mp3/Ogg/Wav). Стало: 0. Трейт **`Decoder`** (`info`/`read`/`set_pos`/`get_pos`) и `StreamOpener` = `&dyn Fn(&str) -> Option<Box<dyn Decoder>>` — без изменений; буферная логика `s_stream.c` (гейты, `s_rawend`, клампы `fileBytes`, EOF loop/stop, ресемплер) была реальной и не тронута.
- **`WavDecoder` — реальный**: `Stream_OpenWAV`/`ReadWAV`/`SetPosWAV`/`GetPosWAV` (snd_wav.c) по памяти файла: RIFF/WAVE/fmt/data (`wav_find_chunk` = `StreamFindNextChunk`), PCM fmt=1, моно/стерео, 8/16 бит; `state.buffsize` = длина заголовка (offset data), `pos` — позиция в PCM без заголовка, `size` = `(len/width/channels)*frame`. `read` клампит к remaining (C), `set_pos` — `newpos`/`-1` при отрицательном. Плюс `from_data(Vec<u8>)` и `new(state)`/`Default`.
- **`Mp3Decoder` — конкретный адаптер над sibling libmpg** (`Stream_OpenMPG`/`ReadMPG`/`SetPosMPG`/`GetPosMPG`/`FreeMPG`, snd_mp3.c): файл читается целиком (`std::fs::read`, эквивалент `file_t*`), чанки по `MPG_FRAME_SIZE=32768` скармливаются через `w3_b061::{create_decoder,feed_mpeg_header,feed_mpeg_stream}` поверх `w3_b061::DriverCore<w3_b063::NeutralBackend>`; `state.temp`/`buffsize`/`pos` — точная буферная семантика C `Stream_ReadMPG` (pos = осталось в temp, buffsize = отдано), `Drop` = `close_decoder`. `get_pos` — кэшированный `mpg123_tell` (`last_tell`, обновляется после decode/seek; у `w3_b061` tell требует `&mut`). Честное ограничение: у текущего sibling-бэкенда (`NeutralBackend` = дефолты трейта `w3_b063`: нет reader/parse/layer) `feed_mpeg_header` не проходит → `open` возвращает `None` fail-closed (без паники); адаптер при этом полный glue и начнёт декодировать PCM без переделки, когда бэкенд B063 получит реальный reader/parse. Ручная сборка (`inner=None`) нейтральна: `read`→0, `set_pos`/`get_pos`→-1.
- **`OggDecoder` — нейтральный** (не паника): бэкенда в C-дереве НЕТ (`stream_game` — только mp3+wav), sibling OGG-декодера под этот трейт нет ⇒ `open`→`None` всегда, `read`→0, `set_pos`/`get_pos`→-1; `info()` — из `StreamState`, как у остальных.
- `STREAM_FORMATS` — таблица `stream_game` (mp3, wav; `"%s%s.%s"`) + третья ogg-запись (нет в C, см. NEEDS); теперь `state.format` в MP3/WAV декодерах указывает на свои записи.
- Проверка cleanup-исполнителем (поверх конкурентной записи): MP3/WAV-адapters сверены с C (`snd_mp3.c`/`snd_wav.c` — `size`/`buffsize`/`pos` семантика совпала, включая C-к quirks), в MP3 `read` добавлен `saturating_sub` на `temp.len()-buffsize` (публичное поле могло уронить вычитание в панику). Перепроверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b033c cargo test` — 21 passed (см. Тесты).

## Отклонения от C (защиты от UB)
- `rate<=0`/`samples<=0` в ресемплере → ранний return (в C — деление на 0 / UB касты).
- `width*channels==0` в fill-циклах → return вместо деления на 0.
- Выходы за `data` при чтении сэмплов → 0 (в C — чтение мимо буфера).
- `S_PrintBackgroundTrackState` возвращает строку вместо `Msg()`-печати; `char[256]` в `String`, обрезанная до 255 байт по границе символа (C режет по байту).
- WAV: проверка WAVE — по байтам RIFF+8 (как `Sound_LoadWAV`), а не по C-стримовому чтению поля длины RIFF в буфер с сравнением с `"WAVE"` (баг оригинала); неподдержанные формы (fmt≠1, не 1/2 канала, не 8/16 бит, rate=0) → `None` вместо UB/деления на ноль; обрезанный файл → `size`/`pcm` урезаны до доступного (C дочитывал бы коротко через `FS_Read`).
- MP3: feed-путь (`feed_mpeg_header`/`feed_mpeg_stream`, как `Sound_LoadMPG`) вместо C handle-пути `open_mpeg_stream`/`read_mpeg_stream` — у sibling `w3_b061` feed-сторона чистая безопасная (слайсы), handle требует сырых `FILE*`/fn-указателей; после успешного `set_pos` дальнейшая подача чанков отключается (`feed_pos=len`, fail-closed), т.к. в feed-режиме seek не переигрывается. Константы `WF_PCMDATA=1`/`WF_MPGDATA=2`/`MPG_FRAME_SIZE=32768` добавлены (dedup).

## NEEDS (интегратору)
- Дедуп локальных типов с главными: `WavData`, `PortableSamplepair`, `ListenerState`, `MusicFade`, `KeyDest`, `StreamState`/`StreamFormat`, алиасы `byte`/`word`/`fs_offset_t`, `bound_f32`.
- Реальный `FS_OpenStream`: маппинг расширения → `STREAM_FORMATS` → `Mp3Decoder::open`/`WavDecoder::open` (`OggDecoder::open` всегда `None`, пока нет бэкенда); сам фолбэк `media/<name>` → bare — уже в портирующих функциях.
- MP3 оживёт, когда у бэкенда `w3_b063` появятся реальные reader/parse/layer (сейчас `NeutralBackend`): адаптер в этом крейте менять не нужно. Для `OggDecoder` — решить, нужен ли вообще и каким бэкендом регистрировать.
- `MovieAudio` (`SCR_GetMovieInfo`/`SCR_GetAudioChunk`, cl_video.c) — подвязать к реальному `cin_audio`.
- Восстановить печать в `s_print_background_track_state` через `Msg` при подключении к движку (сейчас возвращает текст).

## Тесты
`CARGO_TARGET_DIR=/tmp/opencode/real-w3b033 cargo test`: **21 passed, 0 failed** (16 прежних + 5 новых; артефакты — во внешнем target-dir, в батче `target/` нет). Покрыто: fade/volume+bound-клампы, print-state строки, `'*'`/media-фолбэк/set_pos в старте трека, both-empty/no-dma, stop+quirk при выключенном DMA, `"*"`-плейсхолдеры, lerping по rate/cvar, EOF-stop и EOF-loop, все гейты background-трека, ресемплер 16-бит стерео / 8-бит моно / 22050→44100 с лерпом (`[0,500,1000,500]`) / paintedtime-ба́мп, cinematic soundtrack, формы `STREAM_FORMATS` и `FS_StreamInfo`; новые: WAV read/seek/EOF + кламп, WAV-реджекты (fmt/width/channels/truncated/non-WAVE/missing), WAV с диска + интеграция в background-track (реальный кодек за `FS_OpenStream`-опенером), MP3 нейтраль без хэндла + fail-closed open (нет файла/мусор/пусто), OGG нейтральные дефолты. Warnings: прежние (имена dedup-алиасов `byte`/`word`/`fs_offset_t` + 2 unused-assignment в исходных fill-циклах) — не ошибки.
