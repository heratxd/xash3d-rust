# W3-B054 — `xash3d/engine/common/soundlib/libmpg/fmt123.h` → Rust (crate `w3_b054`)

## Файлы
- `Cargo.toml` — package `w3_b054`, edition 2021, ZERO deps.
- `src/lib.rs` — порт + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл.

Источник: 44 строки, из них кода — 2 `#define` (стр. 19-20) и
`enum mpg123_enc_enum` (стр. 22-42). Структур, функций и inline в файле
нет (проверено полным чтением) — портировать нечего, кроме констант/enum.

## API (count: 16 items — 2 размера + 9 констант Enc + enum + алиас + 3 метода/ассоца)
- **2 константы размеров таблиц**: `MPG123_RATES: usize = 9`,
  `MPG123_ENCODINGS: usize = 2` (в C — нетипизированные макросы; `usize`,
  т.к. в C это размерности массивов: `audio_caps[][MPG123_RATES+1][]`
  в frame.h, `my_rates[MPG123_RATES]`/`my_encodings[MPG123_ENCODINGS]`
  в format.c).
- **9 свободных констант `MPG123_ENC_*: i32`** — первичный API ровно как
  в C (enum-подкласс `int`): `ENC_8=0x00f`, `ENC_16=0x040`,
  `ENC_SIGNED=0x080`, `ENC_SIGNED_16=MPG123_ENC_16|MPG123_ENC_SIGNED|0x10`
  (`0x0d0`), `ENC_UNSIGNED_16=MPG123_ENC_16|0x20` (`0x060`),
  `ENC_UNSIGNED_8=0x01`, `ENC_SIGNED_8=MPG123_ENC_SIGNED|0x02` (`0x082`),
  `ENC_ULAW_8=0x04`, `ENC_ALAW_8=0x08`. Составные заданы теми же
  выражениями, что в C (не литералами).
- **1 enum-тип**: `Mpg123EncEnum` — `#[repr(i32)]`, 9 вариантов с точными
  C-именами и значениями (составные раскрыты в литералы `0x0d0/0x060/0x082`
  с комментариями-формулами); `pub type mpg123_enc_enum = Mpg123EncEnum` —
  точное C-имя типа.
- **Rust-методы enum** (в C отсутствуют, добавлены для интеграции int-полей):
  `Mpg123EncEnum::ALL: [Self; 9]` (порядок объявления C), `to_i32(self) -> i32`,
  `from_i32(i32) -> Option<Self>` (`None` для значений вне 9 вариантов —
  в C такие не попадали ни в один `case`).

Семантика сохранена: значения — битовые маски (комментарии C про биты
перенесены в doc-комментарии). Использование в остальном libmpg:
`mpg123_format(mh, rate, channels, int encodings)` (libmpg.c:61,103 —
`MPG123_ENC_SIGNED_16`), `fr->af.dec_enc` (`int`), проверки
`dec_enc & MPG123_ENC_16` (synth.c:271), `switch` по `ENC_*` (format.c).

## Тесты (в `src/lib.rs`, 4 теста)
Размеры таблиц; точные значения всех 9 кодировок + C-формулы составных;
enum == свободные константы, `size_of::<enum>() == size_of::<i32>()`,
все 9 значений различны, round-trip `from_i32`/`to_i32` по `ALL`;
`from_i32` для чужих значений (`0`, `0x100`, `-1`) → `None`.

## NEEDS (для интегратора)
- Внешних типов/зависимостей нет: файл самодостаточен, dedup-локальных
  типов не потребовалось (ни одного внешнего типа не используется).
- Интегратору: домен применения — `format.c`/`synth.c`/`libmpg.c`/`frame.h`
  (таблицы `my_rates`/`my_encodings`, `audio_caps`, `dec_enc`,
  `mpg123_format`). Решить при слиянии: `dec_enc`/`encodings` остаются
  голыми `i32` (как C `int`, тогда свободные константы) или переезжают
  на `Mpg123EncEnum` (тогда конверсия на границах).
- `MPG123_RATES`/`MPG123_ENCODINGS` как `usize`: местам, где в C они
  сравнивались с `int`-счётчиками (циклы в format.c), может понадобиться
  `as i32`-каст.
