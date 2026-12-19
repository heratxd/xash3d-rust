# W3-B060 fix pass vs PASS1

Батч: `batches/W3-B060/` (`w3_b060`, C: `soundlib/libmpg/layer3.c`).
PASS1 был на месте (`src/lib.rs`, 2403 строки) — не переписывался, только минимальный фикс.

## Ошибки до фикса (## W3-B060 в BATCH_TEST_REPORT2.md, воспроизведено `cargo test`)

3× `E0308` mismatched types, lib не компилировался (0 тестов):
1. `src/lib.rs:363` — `t.win[0][i] = t.win[1][i] = <expr as f32>;` — цепочка присваиваний как в C; в Rust присваивание возвращает `()`, поэтому `expected f32, found ()`.
2. `src/lib.rs:366` — та же цепочка для `t.win[0][i+18] = t.win[3][i+18] = ...`.
3. `src/lib.rs:2091` — `iii_hybrid(..., &mut hybrid_out[ch_u], ...)` передавал `&mut [[f32; 32]; 18]`, функция ждёт плоский `&mut [f32]`.

## Фиксы (3 правки в lib.rs + 1 тест-фикс, семантика сохранена)

1. `init_layer3`: оба C-присваивания распакованы во временную `let v = (... ) as f32;` / `let v18 = ...;` с двумя обычными присваиваниями — значения в `win[0]/win[1]` и `win[0]/win[3]` те же, выражение не изменилось.
2. Вызов `iii_hybrid` в `do_layer3`: `&mut hybrid_out[ch_u]` → `hybrid_out[ch_u].as_flattened_mut()` — тот же contiguous `[SSLIMIT][SBLIMIT]` буфер, плоский срез `[f32]` как в C-layout и как ждёт `ts_out`; сигнатура `iii_hybrid` и тип поля `layer3_hybrid_out` не тронуты, unsafe не понадобился.
3. Тест `bitreader_sequence` (скрыт за E0308, вскрылся после компиляции): после `getbits(9)==511` на потоке `0xFF 0x80` следующая позиция 9 — второй бит `0x80` (`1000_0000`) = `0`, тест ошибочно ждал `1`. Ожидание исправлено на `0` (+ комментарий); код битридера не трогался — он соответствует C `get1bit`.

Изменён только `src/lib.rs` (+ этот SUMMARY.md). Остальные 3 warning (лишние скобки :806/:883, unused assignment `mi` :1389) — не ошибки, не трогал.

## Результат

```
cargo test  (batches/W3-B060)
running 11 tests ... ok
test result: ok. 11 passed; 0 failed; 0 ignored
Doc-tests w3_b060: 0 passed; 0 failed
```

GREEN: 11 passed / 0 failed. `pub fn`: 22 (free + методы), todo-тел: 2 (`dct36`/`dct12` — интегратор, как в PASS1; сняты REALIZATION-проходом ниже).

## REALIZATION W3-B060 (external DCT/synth → sibling path-deps)

Было: `Cargo.toml` без зависимостей; тела `dct36`/`dct12` — todo-заглушки
(любой `iii_hybrid`/`do_layer3` с `maxb>0` падал; старый тест
`do_layer3_short_block_maxb0` специально шёл с `maxb=0` мимо IMDCT);
synth — только поля-колбэки `synth_mono`/`synth_stereo`, `None` = вклад 0.

Стало (`src/lib.rs` 2403 → 2646 строк, тесты 11 → 16):

- `Cargo.toml`: path-deps `w3_b052 = { path = "../W3-B052" }`,
  `w3_b067 = { path = "../W3-B067" }` (Cargo.lock обновлён).
- `dct36` — сигнатура B060 сохранена (`&[f32]` на входе), тело —
  `w3_b052::dct36`. Нюанс: B052 мутирует `inbuf` in-place как C
  (кумулятивные суммы), а в B060 вход `&[f32]` — обёртка копирует
  18 сэмплов в scratch; в `iii_hybrid` сегмент `fs_in` потребляется
  один раз, результат тот же. Константы cos/tfcos — из B052 (точные
  f32-литералы тех же выражений `init_layer3`). Ассёрты длин, в т.ч.
  `tsbuf > 17*SBLIMIT` (граница для `ts_out[tsp+1..]` на `maxb=32`).
- `dct12` — сигнатура сохранена, тело — `w3_b052::dct12` (`rawout1`
  перезаимствуется immutably: у B052 он read-only; `wi>=12`, в
  `iii_hybrid` передаётся `win[2]` длины 36).
- W3-B053 (`dct64`) напрямую НЕ подключён: B060 сам `dct64` не зовёт;
  внутри `synth_1to1` батча W3-B067 — его локальный порт dct64.c.
- Synth: API B067 напрямую не ложится в колбэки B060 — там
  `fn(&[f32], &mut SynthHandle)`, здесь `fn(&[f32], &mut Mpg123Handle)`.
  Поэтому аддитивно: поле `Mpg123Handle::synth_handle:
  Option<Box<w3_b067::SynthHandle>>` (по умолчанию `None` — поведение
  как раньше), `pub fn install_synth_b067(fr) -> i32` (свежий
  `SynthHandle` + `init_synth` + `set_synth_functions`; `0` — ок,
  `-1` — нейтральный Err-шов, поле не трогается) и диспетчеры в
  `do_layer3`: колбэк в приоритете, иначе B067-указатели
  `synth_mono`/`synth_stereo` из установленного хэндла, иначе 0.
- API сохранён: все прежние `pub fn`-сигнатуры включая
  `dct36/dct12/iii_hybrid/do_layer3` не тронуты; в `Mpg123Handle`
  только добавлено поле выше, `Default` прежний по поведению.

Новые тесты (5): `dct36_wrapper_zero_and_impulse` (в т.ч. вход не
мутируется обёрткой), `dct12_wrapper_zero_and_impulse`,
`iii_hybrid_real_dct_long_short_mixed` (long/short/mixed при
`maxb=32`), `synth_b067_installed_runs_in_do_layer3`
(`buffer_fill == 18*128`, тишина, decwin заполнен),
`synth_callback_takes_precedence_over_b067` (clip=126, B067 не дёргался).

Результат: `cargo test` GREEN — **16 passed / 0 failed**, doc-tests 0,
лог `/tmp/opencode/real-w3b060`. Остались прежние ворнинги
(3 в B060: скобки :828/:905, unused `mi`) + 2 в депe W3-B067.
`target/` в батче удалён, сборка шла в
`CARGO_TARGET_DIR=/tmp/opencode/real-w3b060-target`.
