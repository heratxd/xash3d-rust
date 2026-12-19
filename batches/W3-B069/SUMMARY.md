# W3-B069 — stb_sprintf.h → Rust (PASS 1)

Источник: `xash3d/engine/common/stb/stb_sprintf.h` (1218 строк, v1.02).
Файл: `src/lib.rs` (1968 строк, zero deps, edition 2021). `todo!()`/заглушек нет.

## API готово (15 pub fn + trait/enum/struct)

- Ядро: `format_into` / `format_into_with_config` поверх трейта `CharSink`
  (аналог `stbsp_vsprintfcb`; sink'и: `String`, `Vec<char>`, `CountingSink`,
  `TruncatingSink`, `CallbackSink`).
- Обёртки: `sprintf`, `vsprintf`, `snprintf`, `vsnprintf`,
  `stbsp_snprintf_compat`, `format_with_config`, `format_cb`, `vsprintfcb`.
- Float-утилиты (реальный порт на битах f64): `real_to_parts`,
  `raise_to_power10`, `real_to_str` (+ `RealToStr`, `SPECIAL`).
- Разделители: `set_separators`/`separators` (thread-local, как глобалы в C)
  и явный `FormatConfig`.
- Аргументы вместо varargs: `FmtArg::{Int32,Int64,UInt32,UInt64,Float,Char,
  Str(Option<&str>),Ptr(u64),N(&Cell<i32>)}` — срез `&[FmtArg]`, `From`-impls.
  `%n` поддержан через `Cell` (без unsafe).

## Что портировано честно

- Весь `vsprintfcb`: флаги `- + space # ' $ _ 0`, `*`-width/precision,
  длины `h hh l ll j z t I64 I32 I`, конверсии `s c n u i d b B o p x X
  a A e E f g G` (+ неизвестные копируются буквально, как в C).
- `scopy`-семантика: ширина/точность/ведущий ноль/запятые/хвосты, включая квирки
  (`%.0d` для 0 → `"0"`; `%p` → верхний hex с паддингом до 16; `%.*d` и т.д.).
- Float полностью: double-double (`dd_mul_hi` разрезанием 27 бит,
  `dd_renorm`, `dd_to_s64`), таблицы `BOT/NEGBOT/TOP/NEGTOP/*ERR`,
  оценка `tens` (617/2048, 1233/4096), округление в int-домене,
  `raise_to_power10`, `%a/%A` hex-float из `real_to_parts`, Inf/NaN,
  денормалы, metric-суффиксы `$/$$/$$$` + `%_`, triplet-коммы в int/float.
- Проверка: 13 юнит-тестов (`cargo test` — ok) + дифференциальная сверка
  с оригинальным C (816 комбинаций формат×значение): расхождений порта нет,
  кроме 4 артефактов самого C-харнесса (`%I64d` с int32-аргументом).

## Отклонения от C (осознанные, задокументированы в lib.rs)

1. `snprintf` возвращает would-be length (по заданию); буквальная семантика
   исходника (возврат записанной длины, результат vsprintfcb там выбрасывается)
   — отдельная `stbsp_snprintf_compat`. При `count==0` оригинал возвращает 0,
   здесь would-be длина.
2. Несовпадение типа аргумента и конверсии — не UB, а документированная
   коэрция; отсутствующий аргумент → 0 / 0.0 / "null".
3. `%` в конце формата печатается буквально (в C — чтение за NUL).
4. `%F` не поддержан (как в оригинале — печатается `F`); `%s`-precision
   режет по байтам с откатом к границе символа (C режет по байтам).
5. `raise_to_power10`: кламп индексов таблиц (в C при недостижимых power —
   UB-чтение); баг макроса `ddtoS64` (ссылка на внешнюю `ph`) исправлен
   параметром. `%.20f` для 0.1 даёт `...550` — как оригинал (предел S64
   в самом алгоритме; сверено с C).
6. Подсчёты длины (return/`%n`/усечение) — в символах; для ASCII = байтам C.

## NEEDS

- Центральный `cargo test` оркестратором (здесь прогнан локально: 13/13 ok,
  предупреждений нет; таргет лежал вне пакета, Cargo.lock убран).
- Если вызывающему коду в движке нужен именно C-возврат усечения — брать
  `stbsp_snprintf_compat`, а не `snprintf`.

## Счётчики

- pub fn: 15; pub trait: 1 (`CharSink`); pub enum: 1; pub struct: 5;
  pub const: 1. Заглушек: 0. Тестов: 13.
