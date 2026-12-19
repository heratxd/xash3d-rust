# W3-B067 — engine/common/soundlib/libmpg/synth.c + synth.h

Крейт `w3_b067` (проверено на диске: `batches/W3-B067/Cargo.toml`). Порт
полифазного синтеза mpg123: `synth_1to1` (DCT64 по 32 субполосам +
оконное суммирование по `decwin`, выход i16 с клиппингом), обёртки
stereo / mono→stereo / mono, локальные копии `dct64` (dct64.c) и
`make_decode_tables`/`INTWINBASE` (tabinit.c) — dedup при интеграции.

## FIX PASS (E0277) — cargo test GREEN: 9 passed, 0 failed

Исходная ошибка: `cannot subtract-assign i32 from isize` (+ парные
add-assign) в `synth_1to1` — `b0`/`window` объявлены `isize`, а
`BLOCK`/`BACKPEDAL` — `i32`. Фикс: касты всего выражения в `isize`
(6 мест, строки ~616-658), арифметика осталась i32 — семантика та же.

Вскрывшиеся следом ошибки/баги (были замаскированы E0277):

- E0499: `write_dct64_outputs(flat, …, flat, …)` — два `&mut` одного
  среза. Функция сплитнута на `write_dct64_out0`/`write_dct64_out1`,
  вызываются по очереди (порядок записей прежний); публичный `dct64` не изменён.
- Дефолты хэндла по `frame.c`: `bo = 1` (frame.c:99), `lastscale = -1`
  (frame.c:82). Было `0`/`0.0` → `scaleval = 0` → `decwin` нулевой → весь выход ноль.
- Odd-ветка `synth_1to1`: `b0 = buf[0]` (offset 0), было `b0 = fr.bo`.
- Even-ветка: `o1 = BUF_STRIDE + bo + 1` (C: `buf[1] + fr->bo + 1`), была голая `bo+1` — out1 писался не в ту корзину, читаемый buf1 оставался нулевым.
- `synth_1to1_m2s`: `ensure_buffer(buffer_fill)` перед дублированием (в C `buffer.data` предвыделен; Vec росла только до `fill-2` → panic на последней позиции).

Тест-баги (не порт), исправлены под C-семантику:

- `dct64_zero_and_nonzero`: ассерт «все `..257` нули» противоречил собственному `o0[1]==1.0` — dct64 пишет только страйдовые позиции (шаг 0x10). Проверяются только они.
- `stereo_zero_silence_and_bo_cycle`: ожидал `bo&0xf==0`, при C-инициализации `bo=1` после 16 кадров `bo&0xf==1`.
- `clipping_counts_and_saturates`: константная полоса 100000 не клиппит и в C (DCT целиком в `out0[256]`, первый кадр его не читает); вход заменён на рамп ×1e6.

## NEEDS

- dedup: слить `SynthHandle`/`dct64`/`make_decode_tables` с центральными батчами (dct64.c, tabinit.c, frame.c) при интеграции — см. комментарии в шапке `src/lib.rs`.
- Предупреждение компилятора `unused_assignments` (`b2 += 32` в `dct64_core`, перезапись до чтения) — оставлено как есть, faithful to C.
