# W3-B035 — `xash3d/engine/client/s_utils.c` → Rust (crate `w3_b035`)

## Files
- `Cargo.toml` — package `w3_b035`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + `#[cfg(test)]` тесты (17 тестов).
- `SUMMARY.md` — этот файл.

Источник: 327 строк, целиком под `#ifndef XASH_DEDICATED` (crate всегда
клиентский вариант). PASS 1: только запись файлов, cargo-тест гоняет оркестратор.

## Public API (count: 25 items + методы)
- **7 портированных функций** (snake_case + алиасы с C-именами, все REAL, stub'ов нет):
  - `s_simple_spline(value: f32) -> f32` (`S_SimpleSpline`) — hermite ease-in/out.
  - `s_zero_crossing_before(src: Option<&W>, sample: i32) -> i32`.
  - `s_zero_crossing_after(src: Option<&W>, sample: i32) -> i32`.
  - `s_convert_looped_position(src, pos, use_loop) -> i32`.
  - `s_get_output_data(src, pos, count, use_loop) -> (count, Option<&[u8]>)`
    (безопасный срез вместо `void**`; клиппинг как в C).
  - `s_set_sample_start(chan, src, pos)` / `s_set_sample_end(chan, src, end)`.
- **2 хелпера**: `zero_x_8(i8)`, `zero_x_16(i16)` (макросы `ZERO_X_8/16`).
- **2 трейта (dedup)**: `WavDataSource` (width/channels/loop_start/samples/
  snd_type/buffer), `MixerAccess` (mixer_sample/forced_end_sample get/set) —
  минимальные движковые зависимости generic-функций.
- **3 локальные структуры (dedup)**: `WavData` (поля `wavdata_t`;
  методы `new`, `sample_size_raw`, `sample_size` с клампом `<=0 -> 1`,
  `is_pcm`), `Mixer` (`sample`, `forced_end_sample: f64`), `Channel { mixer }`.
- **4 константы**: `WF_UNKNOWN/PCMDATA/MPGDATA/TOTALCOUNT = 0..3` (`sndformat_t`).

## Точная семантика сохранена
- Пороги `ZERO_X_8` (`-2 < b < 2`) и `ZERO_X_16` (`-512 < b < 512`), строго.
- Шаг поиска — на один элемент (`pData++`/`--`), **не** на кадр: для стерео
  проверки идут через границу кадров (тест `before_stereo8_one_byte_step`).
- `Before` никогда не проверяет сэмпл 0 (`while sample > 0`); `None`/не-PCM — без изменений.
- Баг оригинала в 16-битном `After`: условие `sample > 0` вместо
  `sample < samples` сохранено (старт с 0 не ищет; тест).
- `ConvertLoopedPosition`: wrap в `[loopStart, samples)`, при `loopSize == 0` —
  позиция минус `loopStart` (как в C); `%` — усекающий, через `wrapping_rem`.
- `GetOutputData`: клиппинг по доступным сэмплам, `count=0` -> `(0, None)`
  (C не трогает выход), отрицательный count возвращается как есть.
- `SetSampleEnd`: `0 -> 1`, подтяжка назад к нулю, кламп к дробной позиции
  микшера с усечением до `i32`, как присваивание в `int`-переменную в C.

## Deviations (only these)
- Чтение за пределами буфера (в C — UB) останавливает поиск; в 16-битный
  `After` добавлена граница `sample < samples` (иначе безграничный проход в C).
- 16-битные сэмплы читаются little-endian (родной `short*` оригинала на x86);
  8-битные — переинтерпретация байта в `i8`.
- `S_GetOutputData`: срез укорочен до фактической длины буфера (C доверяет
  `samples*sampleSize`); при отрицательном count — `None` вместо висячего указателя.

## Tests (17, в `src/lib.rs`)
Spline (0/0.25/0.5/1), пороги ZERO_X, before/after моно-8/16 (найден/не найден,
конец), None/не-PCM/отрицательный старт, стерео-шаг-в-1-байт, баг After16 при
старте 0 и стоп на `samples`, looped-позиция (wrap/без петли/use_loop=false/
loopSize=0), GetOutputData (клиппинг, петля, past-end, 0, отрицательный),
SetSampleStart/End (вкл. кламп с усечением 2.7 -> 2.0), кламп sample_size.

## NEEDS (for integrator)
- Dedup: заменить `WavData`/`WavDataSource` на настоящий `wavdata_t`
  (common.h), `Mixer`/`Channel`/`MixerAccess` — на `mixer_t`/`channel_t`
  (sound.h); `WF_*` — в общий sndformat. Трейты написаны так, что реальным
  типам достаточно дать те же аксессоры.
- Подключить вызовы из s_mix.c/s_main.c/s_vox.c: `pChan.pMixer.sample` —
  `double`, `use_loop` канала, `sfx->cache: Option<&WavData>`.
- Решить судьбу бага After16 (условие `sample > 0`): сохранён как в C —
  при фиксе апстрим убрать одну строку в `s_zero_crossing_after`.
- Проверить стримовые wavdata (buffer пуст при `SOUND_STREAM`): здесь поиск
  просто остановится на первом чтении; в C указатель на реал-байты потока —
  свериться с вызовами.
- Подтвердить LE-предположение для 16 бит на целевой платформе.

## FIX PASS (W3-B035)
- E0606 (`src/lib.rs:210`): `buffer.get(idx)` даёт `&u8`, каст `b as i8`
  невалиден для ссылки. Фикс минимальный, семантика та же (байт как
  signed char): `b as i8` → `*b as i8`.
- `cargo test`: GREEN, 17 passed / 0 failed.
