# W3-B068 — libmpg/tabinit.c (102 строки)

Портирован точно: таблица `intwinbase` и обе функции (`prepare_decode_tables`,
`make_decode_tables`). `DOUBLE_TO_REAL(x)` в этой сборке — `(float)(x)`
(`mpg123.h:86`) → `as f32` от `f64`-выражения. Генерируемые cos-таблицы
считаются в рантайме по той же `f64`-формуле, что и в C (вызов `f64::cos`
не `const fn`, поэтому `const`-таблицы без литералов невозможны; ленивую
инициализацию делают `CosTables::prepared()` и глобальный
`prepared_cos_tables()` — зеркало C-статиков, заполняемых один раз при
инициализации).

## API (src/lib.rs)

- `INTWINBASE: [i64; 257]` — `static long intwinbase[]` дословно (257 значений,
  первое 0, последнее 75038, минимум −9966). C `long` = LP64 `i64`.
- `DECWIN_SIZE = 512 + 32` — размер `fr->decwin` (аллокация в `frame.c:209`).
- `CosTables { cos64: [f32;16], cos32: [f32;8], cos16: [f32;4], cos8: [f32;2], cos4: [f32;1] }`:
  - `CosTables::new()` — нули (C static zero-init);
  - `CosTables::prepare_decode_tables(&mut self)` и свободная
    `prepare_decode_tables(&mut CosTables)` — `(float)(1/(2*cos(PI*(2k+1)/divv)))`,
    `kr = 0x10>>i`, `divv = 0x40>>i`, i = 0..5;
  - `CosTables::prepared()` — готовые таблицы одним вызовом;
  - `pnts(&self) -> [&[f32]; 5]` — зеркало `float *pnts[]` (потребитель:
    `dct64.c`, `pnts[0]+16`, `pnts[1]+8`, …).
- `prepared_cos_tables() -> &'static CosTables` — ленивый глобальный
  (`OnceLock`), аналог C-глобалок + `pnts`.
- `DecodeWindowState` (dedup): `lastscale: f64`, `outscale: f64`,
  `decwin: [f32; DECWIN_SIZE]`; `new()` = дефолты свежего хэндла
  (`lastscale = −1`, `outscale = 1.0` по `frame.c`).
- `make_decode_tables(&mut DecodeWindowState)` — дословный перенос:
  `scaleval = −0.5 * (lastscale < 0 ? outscale : lastscale)`, два цикла
  (i<256 с ростом j, i<512 с убыванием j), запись пары
  `decwin[idx]`/`decwin[idx+16]` при `idx < 528`, `idx -= 1023` каждые 32
  шага, флип знака `scaleval` каждые 64 шага. `idx`/`j` — `i32`, как C `int`
  (промежуточный `idx` уходит в минус — `usize` нельзя).

Тесты в файле (7 шт., не запускались — PASS 1): точные значения
`INTWINBASE`, значения cos-таблиц (`cos64[0]≈0.50060302`, `cos64[15]≈10.190008`,
`cos4[0]≈0.70710677` и др.), монотонность, ленивый глобал, обе ветки выбора
масштаба в `make_decode_tables` (точки: `decwin[32]=1.0` при outscale=2,
`[8]=−75038`, `[512]=5`, `[543]=−5`; при `lastscale=0.5` — `decwin[32]=0.25`,
`[8]=−18759.5`), полная перезапись всех 544 слотов.

## NEEDS

- **dedup `DecodeWindowState`** → настоящий `mpg123_handle_t`: поля
  `lastscale`, `p.outscale` (здесь сплющено в `outscale`), `decwin`
  (в C — `float*` на блок `rawdecwin` из 544 float). При появлении каноничного
  хэндла `make_decode_tables` перецепить на него, локальную копию удалить.
- Потребители: `dct64.c` читает `pnts[]`/`cosXX` через `extern`
  (`mpg123.h:473`) → `prepared_cos_tables().pnts()`; `synth.c:305` /
  `frame.c:748` зовут `make_decode_tables` через указатель в хэндле
  (volume control) → свободная функция + dedup-тип выше. Глобальное
  mutable-состояние C заменено владельцем-структурой + `OnceLock`
  (без `unsafe` статических мутаций).
- Cos-таблицы считаются рантайм-вызовом `f64::cos`, как C в момент
  `prepare_decode_tables()`; если интегратору понадобятся `const`-контексты,
  значения детерминированы (те же `f64→f32` результаты можно вложить
  литералами) — отдельное решение интегратора.
- Cargo не запускался (PASS 1 — центральный тест у оркестратора).
