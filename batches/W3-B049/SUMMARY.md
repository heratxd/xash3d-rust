# W3-B049 — snd_utils.c → Rust (PASS 1 + FIX PASS)

Источник: `xash3d/engine/common/soundlib/snd_utils.c` (284 строки).
Крейт: `batches/W3-B049/` (`w3_b049`, edition 2021, zero deps, `src/lib.rs` — 936 строк).
Статус после FIX PASS: **PASS** — `cargo test` GREEN: 18 passed, 0 failed, 0 ignored (doc-tests: 0).

## API done (real glue)

Все 7 C-функций `snd_utils.c`, с C-именами:

- `Sound_Init` / `Sound_Shutdown` / `Sound_Copy` — таблицы форматов
  (`LOAD_GAME`/`LOAD_NULL`, `STREAM_GAME`/`STREAM_NULL`, данные 1:1),
  для `HOST_NORMAL` игровые таблицы, для прочих stub; `tempbuffer` очищается.
- `Sound_GetApproxWavePlayLen` — реальный `std::fs` (плоские файлы):
  читает заголовок 36 байт + длину из метаданных, проверки
  RIFF/WAVE/fmt, `wFormatTag==1`, каналы 1|2, биты 8|16, миллисекунды
  `datasize / nAvgBytesPerSec / nChannels * 1000`. Чистое ядро
  `sound_get_approx_wave_play_len_from_bytes` / `..._from_slice`.
- `Sound_ConvertToSigned` (+ чистый `convert_to_signed`) — конверт
  unsigned 8-бит → signed, моно/стерео ветки как в C.
- `Sound_ResampleInternal` (+ чистое ядро `resample_internal_buffer`) —
  арифметика 1:1: `stepscale`, fast-path при равных rate/width==1
  (только конверт), общий случай фикс-поинт `*256`, 8↔16 бит,
  `loopStart/stepscale` (кроме `-1`), `MsgDev`-строка возвращается
  в `ResampleOutput::log_msg`.
- `Sound_Process` — баг оригинала сохранён: всегда возвращает `false`
  (C:283) даже при успешном resample; есть исправленный `Sound_Process_fixed`.

Адаптации (задокументированы в шапке `lib.rs`): глобалы C (`sound`,
`host.soundpool`, `sound.tempbuffer`) → явное состояние `sndlib_t` +
`tempbuffer` параметром; fn-указатели таблиц лоадеров/стримеров →
enum `LoadFuncKind`/`StreamOps` (сами лоадеры — `snd_wav.c`/`snd_mp3.c`,
DEDUP, здесь только данные таблиц); `Mem_*`/`FS_*`/`MsgDev` — DEDUP
(пул → `Vec`, ФС → `std::fs`, лог → поле результата); сэмплы 16-бит — LE.
Локальные DEDUP-копии типов: `wavehdr_t`/`chunkhdr_t` (с `parse`),
`wavdata_t`, `sndlib_t`, `instance_t`, флаги `SL_*`/`SOUND_*`, `OUTBUF_SIZE`,
`RIFFHEADER`/`WAVEHEADER`/`FORMHEADER`/`DATAHEADER` (soundlib.h:88-91).

## STUB / NEEDS (для интегратора)

- Реализации лоадеров/стримеров (`Sound_LoadWAV`/`Sound_LoadMPG`,
  `Stream_*WAV`/`Stream_*MPG`) в этом файле нет — это другие файлы
  soundlib (DEDUP), здесь только таблицы и enum-виды вместо fn-указателей.
- Подключить к движку: глобал `sound` (`sndlib_t`), пул `Mem_*` вместо
  `Vec`, виртуальная ФС `FS_*` вместо `std::fs` в `Sound_GetApproxWavePlayLen`,
  `MsgDev` → `log_msg`, зарегистрировать таблицы в soundlib.

## FIX PASS (W3-B049, E0308 из BATCH_TEST_REPORT2.md)

1. **E0308, `src/lib.rs:396`** (`sound_get_approx_wave_play_len_from_bytes`):
   `wav.nSamplesPerSec.wrapping_mul(wav.nChannels)` — `i32` × `i16`.
   Минимум: `wav.nChannels.into()` (подсказка компилятора). Семантика
   сохранена: в C (`snd_utils.c:133`) `short` промоутится в `int`,
   результат — мёртвый код в обоих вариантах (`_approx_samples` никуда
   не пишется), `wrapping_mul` как был.
2. **Вскрытый после компиляции падающий тест** `header_consts_are_le_magic`:
   тест прав, реализация была нет — сверено с `soundlib.h:88-91`:
   `WAVEHEADER` в порте был записан в прямом порядке
   (`'W'<<24 … 'E'`), в C — `('E'<<24)+('V'<<16)+('A'<<8)+'W'`;
   `DATAHEADER` — аналогично перевёрнут (`'d'<<24 … 'a'` вместо
   `('a'<<24)+('t'<<16)+('a'<<8)+'d'`). `RIFFHEADER`/`FORMHEADER`
   соответствовали C. Исправлены обе константы под C; реализация
   функций не тронута (константы используются только в проверке
   заголовка и, для `DATAHEADER`, нигде в логике). До фикса тесты
   `approx_len_*` проходили циклически: хелпер сам писал константы
   в заголовок; `header_consts_are_le_magic` якорил их к литералам.

## Тесты (внутри lib.rs, 18 шт.)

Таблицы/`Sound_Init` (normal/null), `Sound_Copy`, approx-len
(стерео 0.5 c, моно 8-бит 1000 мс, отказы: короткий/не RIFF/24 бита/
3 канала/нет файла), конверт моно/ стерео, resample (fast-path identity,
16→8 downsample, 8→16 same rate, стерео 8→16 upsample,
стерео 16→16 downsample), обёртка `Sound_ResampleInternal`,
`Sound_Process`/`_fixed` (включая сохранённый баг «всегда false»),
константы заголовков.

```
cargo test  # в batches/W3-B049/
test result: ok. 18 passed; 0 failed; 0 ignored   (15 предсуществующих naming-warnings)
```

Изменения только в `batches/W3-B049/` (`src/lib.rs` — 3 правки выше, этот файл).
