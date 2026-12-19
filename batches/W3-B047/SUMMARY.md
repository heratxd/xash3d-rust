# W3-B047 — snd_main.c → Rust (PASS 1, файлы только; cargo test — оркестратор)

## SOUND BACKEND

Аудит против C (`common/soundlib/snd_main.c`, `snd_wav.c`, `snd_utils.c`,
`client/s_load.c`): диспетчер snd_main во PASS 1 был реальным, но
декодеров не было вообще — таблицы форматов пустые, `FS_LoadSound` всегда
уходил в "soundlib offline". WAV парсинга (RIFF/fmt/cue/data) не было,
f32-представления — тоже.

Реализовано (аддитивно, существующий API не изменён):

- `decode_wav_to_f32(&[u8]) -> Option<DecodedWav>` — порт `Sound_LoadWAV`
  для PCM: RIFF/WAVE, fmt==1, channels ∈ {1,2}, bits ∈ {8,16}, cue-чанк →
  `loop_start` (+длина лупа через LIST/mark как в C), data →
  interleaved f32 (`(b-128)/128` для 8-bit, `v/32768` для 16-bit LE).
  Все чтения bounds-checked: битый/обрезанный буфер → `None` (в C
  разыменовывалось без проверки). MP3-в-WAV (fmt 85) — `None`.
- `sound_load_wav` — `LoadFunc` для таблиц: пишет состояние в `SndLib`
  (`wav` — сырой PCM слепок как в C, 8-bit сконвертированный в signed;
  `decoded` — f32 для микшера). `SndLib` получил аддитивное поле `decoded`.
- `default_load_formats()` / `init_sound_lib()` — таблица `load_game`
  из snd_utils.c (только WAV-записи `"sound/%s%s.%s"`/`"%s%s.%s"`; MPG
  декодера в батче нет) — аналог `Sound_Init` для HOST_NORMAL без MPG.

Как интегратору звать: `let mut lib = init_sound_lib();` →
`lib.load_sound(&backend, "foo.wav", None)` → `pack.buffer` (PCM) +
`lib.decoded` (f32, читать сразу после load — следующий load его сотрёт)
+ `pack.rate/channels/samples/loop_start`; f32 уходит в микшер батча
W3-B030 (`WavData.samples`).

Тесты: `CARGO_TARGET_DIR=/tmp/opencode/rt-b047snd cargo test` —
**23 passed; 0 failed**. Новые: synthetic WAV 16-bit stereo/22050 и
8-bit mono/11025 (samples/rate/значения), отказы (не RIFF, обрезок,
3 канала, 24 бита, пустой data), `sound_load_wav` + загрузка через
`fs_load_sound` с реальной таблицей.

Источник: `xash3d/engine/common/soundlib/snd_main.c` (286 строк, 10 функций).
Крейт: `w3_b047`, edition 2021, zero deps, `src/lib.rs` (20 тестов).

## Сделано REAL (диспетчерская логика, не стабы)

- `SndLib::sound_reset` (`Sound_Reset`): сброс только текущего состояния
  (`type=WF_UNKNOWN`, rate/width/channels/loopstart/samples/flags/size=0,
  `wav=None`); таблицы, `tempbuffer`, `cmd_flags` не трогаются — как в C.
- `SndLib::sound_pack` (`SoundPack`): перенос состояния в `WavData` с
  кастами C (`int→u16/u8`, `uint→i32`, `int→u32`). Отклонение: буфер
  забирается `mem::take`, а не шарится указателем (владение Rust).
- `fs_load_sound` (`FS_LoadSound`) 1:1: reset → совпадение ext с таблицей
  режет расширение и ставит `anyformat=false` (иначе все форматы) →
  хак `#`+буфер пропускает файловую фазу → файловая фаза по formatstring
  (`sound/%s%s.%s`/`%s%s.%s`, пустой файл не считается: `filesize>0`) →
  внутренняя фаза по буферу → при провале offline-D_NOTE или D_WARN
  (кроме `#`-имён). Квирк anyformat (имя не режется, путь `foo.ogg.wav`)
  сохранён и покрыт тестом.
- `fs_free_sound`: `Some` дропает буфер+пак, `None` → D_WARN.
- `fs_open_stream`: та же ext/anyformat-логика, первому успешному
  `openfunc` присваивается его формат (`stream->format = format`);
  провал → offline-D_NOTE / couldn't open-D_NOTE (в C оба D_NOTE).
- `fs_stream_info`: `loopStart=-1`, `flags=SOUND_STREAM`, `samples=0`,
  `buffer=None`, rate/width/channels/size/type из потока. Отклонение:
  свежий `WavData` вместо общей C `static`.
- `fs_read_stream`/`fs_get_stream_pos`/`fs_set_stream_pos`/`fs_free_stream`:
  все C-гарды (`NULL`-поток, нет формата, нет колбэка, `bytes<=0`/NULL-буфер
  → 0 / -1 / no-op) и диспетчер в колбэки формата.
- Хелперы 1:1: `file_extension` (`FS_FileExtension`: последняя точка после
  последнего `/ \ :`), `strip_extension` (`FS_StripExtension`, включая
  квирк `.wav` без обрезки), `format_path` (`Q_sprintf` с 3×`%s`).

## API

Done (REAL): типы `WavData`, `SndLib` (=`sndlib_t`), `LoadWavFmt`,
`StreamFmt`, `Stream` (=`stream_t`), `MsgLevel`; константы `WF_*`,
`SOUND_*` (`LOOPED/STREAM/RESAMPLE/CONVERT16BIT`), `OUTBUF_SIZE`;
функции `fs_load_sound`, `fs_free_sound`, `fs_open_stream`,
`fs_stream_info`, `fs_read_stream`, `fs_get_stream_pos`,
`fs_set_stream_pos`, `fs_free_stream` (+ методы `load_sound`/`open_stream`/
`sound_reset`/`sound_pack`); колбэки `LoadFunc`, `StreamOpenFunc`,
`StreamReadFunc`, `StreamSetPosFunc`, `StreamGetPosFunc`, `StreamFreeFunc`.

Stub/DEDUP-поверхность (локальные, настоящий бэкенд — у потребителей):
- Треит `SoundBackend` (`load_file` = `FS_LoadFile(...,false)`,
  `msg_dev` = `MsgDev` D_NOTE/D_WARN) — помечен DEDUP.
- Типы `wavdata_t`/`sndlib_t`/`loadwavfmt_t`/`streamfmt_t`/`stream_t`
  и константы — минимальные подмножества common.h/soundlib.h, помечены
  DEDUP; `stream_t.file`+`ptr` слиты в `Stream.state: Option<Box<dyn Any+Send>>`.
- Декодеры форматов сюда не входят: `loadfunc`/`openfunc` — колбэки
  таблиц, их заполняют `Sound_LoadWAV`/`Sound_LoadMPG`/`Stream_Open*`
  (snd_wav/snd_mp3) и `Sound_Init` (snd_utils.c) при интеграции.
- Отклонение: запись с formatstring, но без loadfunc/openfunc,
  пропускается, а не разыменовывает NULL как в C.

## NEEDS

- Реальный `SoundBackend` поверх движковой FS (`FS_LoadFile`) и `MsgDev`;
  связать таблицы с `load_game`/`stream_game` (snd_utils.c) и декодерами
  WAV/MPG (`Sound_LoadWAV`/`Sound_LoadMPG`, `Stream_Open/Read/SetPos/GetPos/FreeWAV|MPG`)
  под сигнатуры `LoadFunc`/`Stream*Func` (декодер пишет в `SndLib`, а не в глобалку).
- `Mem_Alloc` пула `host.soundpool`/`Mem_Free` заменены владением `Vec<u8>` —
  при интеграции на единую аллокацию движка не требуется, но `WavData.buffer`
  потребители ждут как `byte*` — нужен адаптер владения на границе.
- Тесты (20) гоняет центральный cargo test: фейковые loadfunc/openfunc,
  HashMap-бэкенд; PASS 1 по заданию не запускались.

## FIX PASS (W3-B047)

- Центральная ошибка E0382 (`use of partially moved value: pack`) в
  `fs_free_sound` (`src/lib.rs`): `drop(pack.buffer)` частично мувил `pack`,
  после чего `drop(pack)` запрещён компилятором.
- Фикс (минимальный, семантика сохранена): деструктуризация
  `let WavData { buffer, .. } = pack; drop(buffer);` — буфер дропается
  явно (`Mem_Free(pack->buffer)`), остальные поля `WavData` — скаляры `Copy`,
  их дроп эквивалентен `Mem_Free(pack)`. Поведение для `None` (D_WARN) не изменено.
- Проверка: `cargo test` — GREEN, 20 passed / 0 failed / 0 ignored
  (+ 0 doc-tests). Остались 6 pre-existing warnings про сравнения
  function pointers в derive `PartialEq/Eq` — вне скоупа фикса, не трогались.

## SOUND BACKEND (retry, 2026-12-19)

### Аудит против C (`xash3d/engine/common/soundlib/snd_main.c` 286 стр., `snd_wav.c` 469 стр., `s_load.c` в `engine/client/`)

`snd_main.c` — REAL с PASS 1 (диспетчер `FS_LoadSound`/`FS_OpenStream`/стримы, см. выше). Декодеров форматов в батче не было: `loadfunc`/`openfunc` — колбэки таблиц, `Sound_LoadWAV` (`snd_wav.c`) и `Sound_LoadMPG`/`Stream_Open*` (`snd_mp3.c`, `libmpg/`) не портированы. С точки зрения звука — стаб: `FS_LoadSound` без реальной таблицы форматов возвращал `None` ("soundlib offline").

### Реализовано в retry (этот проход + предыдущий уложившийся агент)

Реальный порт `Sound_LoadWAV` для PCM WAV (без новых крейтов):

- `pub fn decode_wav_to_f32(data: &[u8]) -> Option<DecodedWav>` — RIFF/WAVE проверка, `fmt `-чанк (`audioFormat==1`), только mono/stereo, rate 8000..192000, bits 8/16, `cue `-чанк → `loop_start` (+длина лупа через LIST/mark как в C), `data`-чанк. Выход: `DecodedWav { rate, channels, bits, loop_start, samples (per-channel), samples_f32: Vec<f32> interleaved }`, нормализация 8-bit unsigned `(b-128)/128`, 16-bit LE `v/32768`.
- `pub fn sound_load_wav(sound: &mut SndLib, _name: &str, buf: &[u8]) -> bool` — `LoadFunc`: пишет сырой PCM в `sound.wav` (8-bit как signed, как в C) и f32 в `sound.decoded` (аддитивное поле `SndLib.decoded: Option<Vec<f32>>`, чистится в `sound_reset`). MP3-в-WAV (`fmt==85`) — `false`, декодер MPG в батч не входит.
- `pub fn default_load_formats() -> Vec<LoadWavFmt>` + `pub fn init_sound_lib() -> SndLib` — `load_game`-таблица только WAV-часть (`"sound/%s%s.%s"`, `"%s%s.%s"`, ext `wav`), сетап без MPG.
- Расхождения с C (безопасность): все чтения с bounds-check, битый/обрезанный файл → `None/false` вместо разыменовывания за границей; `MaxSamples` лимита C нет (входной буфер уже в памяти).

Retry-фиксы: `SndLib::take_decoded() -> Option<DecodedWav>` (забрать f32 текущего звука для микшера B030 без повторного декода; NB `sound_reset` в начале каждого `fs_load_sound` сбрасывает и `decoded`); ручные `PartialEq/Eq` для `LoadWavFmt`/`StreamFmt` по адресам fn-указателей (`as usize`) вместо derive — сняты 6 warn `fn_addr_eq` (derive на `Option<fn>`).

Не реализовано: MPG (`snd_mp3.c`, `libmpg/`) и stream-декодеры WAV (`Stream_OpenWAV` и др.) — музыка/стриминг вне минимального пути; `Sound_Process` (resample/convert16) из `snd_utils.c` не портирован (миксер B030 делает свой resample).

### Спека интегратору

```rust
// Загрузка звука для движка (W3-B030 SoundEngine::load_sound):
let mut lib = w3_b047::init_sound_lib();            // таблицы с WAV-декодером
let pack = lib.load_sound(&engine_fs_backend, "sound/foo.wav", None); // FS_LoadSound
// pack: WavData{rate,width,channels,loop_start,samples,typ,flags,buffer: Option<Vec<u8>>}
// f32 для микшера — ДО следующей загрузки (sound_reset всё сбросит):
let dec = lib.take_decoded();                        // Option<DecodedWav>
// либо напрямую: w3_b047::decode_wav_to_f32(&bytes) -> Option<DecodedWav>
// W3-B030 WavData::new(loop_start, rate: i32, channels: u8, frames: i32, samples: Vec<f32>)
// кладётся в Sfx.cache; микшер возьмёт через Clip::from_wav.
```

Сигнатуры (дословно): `pub fn decode_wav_to_f32(data: &[u8]) -> Option<DecodedWav>`, `pub struct DecodedWav { pub rate: u16, pub channels: u8, pub bits: u8, pub loop_start: i32, pub samples: i32, pub samples_f32: Vec<f32> }`, `pub fn sound_load_wav(sound: &mut SndLib, _name: &str, buf: &[u8]) -> bool`, `pub fn default_load_formats() -> Vec<LoadWavFmt>`, `pub fn init_sound_lib() -> SndLib`, `SndLib.decoded: Option<Vec<f32>>`, `pub fn take_decoded(&mut self) -> Option<DecodedWav>`.

Проверка: `SDL_AUDIODRIVER=dummy CARGO_TARGET_DIR=/tmp/opencode/rt-w3-b047snd2 cargo test` — 24 passed, 0 failed, 0 ignored (+ 0 doc-tests). Новые тесты: `decode_wav_16bit_stereo_synthetic`, `decode_wav_8bit_mono_and_rejects` (3 канала/24 бита/пустой/обрезанный/мусор → `None`), `sound_load_wav_fills_sndlib_and_default_table_loads` (прямой LoadFunc + через `fs_load_sound` с `#`-хаком без диска), `take_decoded_round_trips_and_clears`, `load_resets_stale_state_before_attempt`. Предупреждений `fn_addr_eq` нет. target/ и Cargo.lock в батче удалены.
