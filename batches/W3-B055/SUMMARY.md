# W3-B055 — libmpg/format.c → Rust

Источник: `xash3d/engine/common/soundlib/libmpg/format.c` (435 строк).
Пакет: `w3_b055`, edition 2021, zero deps, только `src/lib.rs`.

## Сделано (REAL, не stub)

Все 24 C-функции файла портированы:

- Публичные (15): `mpg123_rates`, `mpg123_encodings`, `mpg123_encsize`,
  `frame_output_format`, `mpg123_fmt_all`, `mpg123_format_none`,
  `mpg123_format_all`, `mpg123_format`, `mpg123_format_support`,
  `invalidate_format`, `decoder_synth_bytes`, `samples_to_bytes`,
  `bytes_to_samples`, `outblock_bytes`, `postprocess_buffer`.
- Static-хелперы (9): `good_enc`, `rate2num`, `enc2num`, `cap_fit`,
  `freq_fit`, `mpg123_fmt_none`, `mpg123_fmt`, `mpg123_fmt_support`,
  `conv_s16_to_u16`.
- Дополнительно: `frame_freq` + таблица `FREQS` из `parse.c` (нужна
  `freq_fit`), `s16_to_u16_sample` — разложение конверсии одного сэмпла.

Логика сохранена построчно, включая C-к quirks:

- `mpg123_encsize` всегда возвращает 2 (`sizeof(short)`), аргумент
  игнорируется; ветка `encsize > 2` в `frame_output_format` потому
  недостижима — как в оригинале.
- Вторая попытка в `frame_output_format` с диапазоном
  `f0 <= 2 ? 2 : f0 .. MPG123_ENCODINGS` при `f0=0` пуста — дословно.
- `mpg123_fmt_all` крутит `rate` до `MPG123_RATES+1` включительно
  (запасной слот caps) — как в C.
- Совпадение encoding-маски в `mpg123_fmt` — побитовое
  `(my_encodings[ie] & encodings) == my_encodings[ie]`
  (напр. маска только unsigned16 не разрешает signed16).
- `bytes_to_samples` — последовательное целочисленное деление
  `b / encsize / channels`; `invalidate_format` обнуляет только
  `encoding`/`channels`/`rate`.
- Конверсия: единственная в этом билде — s16→u16
  (`conv_s16_to_u16`, значение `(s+32768) as u16`, native endian,
  непарный хвостовой байт при нечётном `fill` не трогается).
  8-битных/float конвертеров в `format.c` нет: таблицы урезаны до
  `SIGNED_16`/`UNSIGNED_16` — они не выдумывались.

NULL-семантика C: публичные хендл/parm-функции принимают `&mut`, а
NULL-ветки (`BAD_PARS`/`0`) сохранены в приватных `Option`-хелперах
`mpg123_fmt_none`/`mpg123_fmt`/`mpg123_fmt_support` и покрыты тестами.
`mpg123_rates`/`mpg123_encodings` в C пишут в указатели-выходы
(допустим NULL) — в Rust возвращают срезы.

## DEDUP (помечено в коде)

Локальные минимальные копии типов из `frame.h`/`mpg123.h`/`fmt123.h`,
нужны только поля, используемые `format.c`:

- `AudioFormat` (`audioformat_t`), `Mpg123Parm` (`mpg123_parm_t`, с ним
  `AudioCaps` = `[[[i8; 2]; 10]; 2]`), `OutBuffer` (`outbuffer_t`,
  только `data`+`fill`), `Mpg123Handle` (минимум: `stereo`,
  `sampling_frequency`, `p`, `af`, `buffer`, `err`),
  `MpgOffT = c_long`.
- Константы: `MPG123_RATES/ENCODINGS`, `NUM_CHANNELS`, коды ошибок
  (`OK/ERR/BAD_OUTFORMAT/BAD_CHANNEL/BAD_RATE/BAD_HANDLE/BAD_PARS`),
  флаги (`FORCE_MONO/FORCE_STEREO/AUTO_RESAMPLE`), кодировки
  (`ENC_*`) и `FREQS` из `parse.c`.

При дедупликации с frame/parse/mpg123-батчами эти определения должны
уступить место каноническим типам handle/parm/af.

## Stub

Нет. Все функции рабочие; тесты в `src/lib.rs` (15 шт.): таблицы,
fmt_all/support/none, маска кодировок, bad channel/rate → `err`,
`frame_output_format` (база/no-change, force mono/stereo, flip
стереофоничности, down_sample, auto-resample, unsigned16→dec signed16),
invalidate, samples↔bytes, s16→u16 (+чётность fill), postprocess.

## NEEDS

- Оркестратору: дедуп типов/констант выше при сведении libmpg-батчей;
  канонический `frame_freq`/`FREQS` должен владеть parse-батч.
- Предусловия вместо C-UB (паника в Rust): `channels` в 1..=2 в
  `cap_fit`, `0<=f0<=f2<=MPG123_ENCODINGS`, `sampling_frequency` в
  0..9, `down_sample` неотрицателен и < разрядности `long`,
  `encsize`/`channels` ненулевые в `bytes_to_samples`.
- Центральный `cargo test` — за оркестратором (PASS 1: только файлы;
  локально проверено `rustc --test` сборкой в /tmp — 15/15 ok).
