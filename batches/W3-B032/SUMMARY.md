# W3-B032 — s_mouth.c

Источник: `xash3d/engine/client/s_mouth.c` (155 строк)
Крейт: `w3_b032`, edition 2021, ZERO deps, `src/lib.rs`

## API — сделано (REAL, чистая математика)

Все 4 функции оригинала портированы 1:1, включая квирки C:

- `snd_init_mouth(entities, entnum, entchannel)` — `SND_InitMouth`:
  только `CHAN_VOICE|CHAN_STREAM` и `entnum > 0`, при найденной
  сущности — сброс `mouthopen/sndavg/sndcount`.
- `snd_close_mouth(entities, ch)` — `SND_CloseMouth`: только VOICE/STREAM,
  проверки `entnum > 0` НЕТ (как в C), закрывается только `mouthopen`.
- `move_mouth8(mouth, pdata)` / `move_mouth16(mouth, pdata)` — чистые ядра:
  шаг `80 + (byte & 0x1F)`, сумма `abs()` по `CAVGSAMPLES=10` сэмплам,
  накопление между вызовами, при `sndcount >= 10` —
  `mouthopen = (byte)(sndavg / 10)` + сброс накопителей.
  В 16-битной шаг и модуль берутся от клампнутого/сдвинутого значения
  (`bound(-32767, x, 0x7ffe) >> 8`), как в C.
- `snd_move_mouth8/16(entities, ch, source, count)` — обёртки: нет
  сущности → выход до источника; `source == None` (C: `pdata == NULL`) →
  рот не тронут (даже предзаполненный `sndcount >= 10`). Проверки типа
  канала в C нет — в порте тоже нет.
- `channel_output_pos(ch)`: sentence+currentWord → его `sample`,
  sentence без слова → `0` (не pMixer!), иначе `pMixer.sample`;
  `double→int` — усечение к нулю.
- Хелперы: `Mouth::{new,reset,close}`, `is_mouth_channel`,
  `clamp16`, `downsample16` (`32767→127`, `-32768→-128`).
- Типы/константы: `Mouth` (`repr(C)`, `u8, u8, i32` — `mouth_t` 1:1),
  `CAVGSAMPLES = 10`.

## Dedup-трейты (минимальные движковые зависимости)

- `MouthEntities::mouth_mut(entnum)` — канон `CL_GetEntityByIndex`.
- `MouthChannel` — нужные поля `channel_t`/`mixer_t` из sound.h.
- `MouthSource8` / `MouthSource16::output_data(pos, count, use_loop)` —
  канон `S_GetOutputData` по `wavdata_t`: `Some(slice)` ровно когда C
  выставляет `*pData != NULL`, срез = вернувшаяся область от позиции.
- `CHAN_VOICE = 2`, `CHAN_STREAM = 5`, `Byte = u8` — канон const.h.

## Stub / отклонения

- Логика — не stub, вся REAL. Stub по построению только движковая
  интеграция за трейтами (см. NEEDS).
- `sndavg += savg` — `wrapping_add` вместо знакового переполнения C (UB);
  в штатном потоке сумма ≤ 10·128, недостижимо.
- `double→i32` через Rust `as` (насыщение) вместо C UB вне диапазона.
- В C весь файл под `#ifndef XASH_DEDICATED`; крейт безусловный —
  включение на dedicated-сборке решает центральная сборка.
- Отрицательный `count` из C (`i < count` как uint) не воспроизводится:
  источник-трейт при count ≤ 0 возвращает `None` (в C такой путь —
  выход за буфер, вызывающие так не делают).

## NEEDS

- Канонические `cl_entity_t.mouth`/`mouth_t`, `channel_t`, `wavdata_t`,
  `qboolean` при дедупликации; `CL_GetEntityByIndex` → `MouthEntities`.
- Реализация `S_GetOutputData` + `S_ConvertLoopedPosition` (s_utils.c,
  width/channels/sampleSize, looping) → `MouthSource8/16`.
- Вызывающие (s_mix.c) передают настоящий channel/source/count.

## Тесты (17, в src/lib.rs)

Полный флаш 8/16, тишина, `-128`, `32767`/`-32768`, шаг по младшим
5 битам и по сдвинутому сэмплу (ловушки на индекс 80 vs 111),
накопление между вызовами, флаш при предзаполненном `sndcount >= 10`,
`channel_output_pos` (sentence +/- word, trunc), гейты Init/Close
(включая `entnum=0` в Close), обёртки: `None`-источник не трогает рот,
нет сущности → источник не спрашивается, нет проверки канала,
pos пробрасывается в источник. Центральный `cargo test` — за оркестратором.

## FIX PASS (W3-B032)

- Лог (`BATCH_TEST_REPORT.md`, секция `## W3-B032`): `expected ';', found
  'viability'` в `src/lib.rs:271-272` — после
  `self.mouths.get_mut(&entnum)` стояла строка `viability: None`.
- В текущем файле этого токена нет (`grep viability` — пусто): impl
  `MouthEntities::mouth_mut` цел (`src/lib.rs:269-273`, возврат
  `self.mouths.get_mut(&entnum)` без `;` — хвост выражения функции).
  Файл полный (552 строки), не обрезан: все 4 функции C-оригинала
  (`SND_InitMouth`/`SND_CloseMouth`/`SND_MoveMouth8`/`SND_MoveMouth16`,
  `xash3d/engine/client/s_mouth.c`, 155 строк) сверены 1:1, семантика
  не менялась, правка кода не понадобилась.
- `cargo test` в `batches/W3-B032/`: **17 passed; 0 failed; 0 ignored**
  (unit), doc-tests 0. GREEN.
