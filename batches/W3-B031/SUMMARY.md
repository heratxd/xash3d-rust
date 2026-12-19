# W3-B031 FIX PASS — s_mix.c

## Итог
- До фикса: 19 passed / 3 failed (central), 22 теста всего.
- После фикса: **23 passed / 0 failed** (22 исправленных/исходных + 1 новый регрессионный).
  `cargo test` и `cargo test --release` — GREEN, warnings нет.

## Разбор падений (судья — C `xash3d/engine/client/s_mix.c`, проверено также компиляцией C-сниппетов gcc)

Все три падения — ошибки ожиданий в тестах, код был прав:

1. `mix8_stereo_rate1_fast_path`
   - Было ожидание: right = -32386. Стало: **32258**.
   - C: `snd_scaletable[127][j] = ((signed char)j) * 127 * 2`; для байта 127 это `127*127*2 = 32258`.
     -32386 не получается ни из одного байта/масштаба. gcc: `scale127_127=32258`.

2. `mix_data_to_device_mono16_exact_end_then_finished`
   - Было: -996. Стало: **-997** для `(-1000*255)>>8`.
   - В C это арифметический сдвиг (на x86/gcc — floor, не trunc к нулю): -255000>>8 = -997.
     gcc подтвердил.

3. `transfer_wraps_and_clamps`
   - Было: `[5000,5001,6000,6001,2000,2001,3000,3001]`.
   - Стало: `[5000,5001,6000,6001,3000,3001,32767,-32768]`.
   - По C `S_TransferPaintBuffer` при dma_samples=8, endtime=6: первый blast пишет
     paint[0..4] в слоты 0..3 (frame3 клампится), второй (lpaintedtime=4, lpos=0)
     перезаписывает только слоты 0..1 из paint[4..6]; слоты 2..3 остаются
     paint[2]=(3000,3001) и клампнутым frame3. Симуляция C в gcc дала ровно это.

## Латентные расхождения с C, исправленные в коде

- `MIX_MixPaintbuffers`: приведён к дословному порядку C (`pbuf3=pbuf1`, затем чтение `pbuf2`),
  а не снимок обоих источников. При `ibuf3==ibuf2` результат теперь как в C: 150, а не 600.
  Добавлен тест `mix_paintbuffers_alias_dest_eq_src2_follows_c_order` (gcc по C: 150 150).
- `S_MixDataToDevice`: произведения `rate*sampleCount` и `outputSampleCount*rate` теперь
  float (как в C), а не double — округление при продвижении `pMixer.sample` совпадает с C.
- `cubic_interp`: финальная сумма — `wrapping_add` (C int на практике двухдополнительно; без паники в debug на экстремальных входах, на обычных значениях без изменений).
- Убран `unused_mut` warning.

Остальной аудит против s_mix.c (paint/mix 8/16, scaletable, transfer reverse/clamp,
upsample linear/cubic, clear/compress, stream buffer, zero-volume ветка) — расхождений не нашёл.

## Файлы
- Изменён только `src/lib.rs` в этой папке + этот `SUMMARY.md`.
