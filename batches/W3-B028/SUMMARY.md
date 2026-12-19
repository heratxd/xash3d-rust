# W3-B028 — s_dsp.c (DSP-звук)

Источник: `xash3d/engine/client/s_dsp.c` (947 строк)
Крейт: `w3_b028`, edition 2021, ZERO deps, `src/lib.rs`

## API (done)

- Dedup-локальные типы (канон `sound.h`): `SamplePair{left,right}` (repr C),
  `SOUND_11K/22K/44K/DMA_SPEED`, `CLIP_MAX=32760`, `clip(x)`.
- Хост-трейт `DspHost { random_long, in_menu, water_level }` (dedup:
  `Com_RandomLong`, `cls.key_dest`, `s_listener.waterlevel`) + автономный
  `SimpleDspHost` (LCG, для тестов).
- `SxPreset` + таблица `RGSXPRE[29]` дословно по C; `preset(i) -> Option`.
- Константы: `MONODLY/REVERBPOS/REVERBPOS2/STEREODLY/MAXDLY`,
  `MAX_DELAY/MAX_MONO_DELAY/MAX_REVERB_DELAY/MAX_STEREO_DELAY`,
  `MAX_ROOM_TYPES=29`, `REVERB_XFADE=32`, `PROFILE_SAMPLES/CALLS`.
- `DelayLine` (`dly_t`, поле `mod` → `mod_period`, линия — `Option<Vec<i32>>`):
  `is_active`, `free_line`, `move_pointer` (+ свободная `dly_move_pointer`),
  `delay_at`, `do_reverb_for_one`. Алиас `Dly`.
- `DspCvars`: все cvar-значения из `SX_Init` с дефолтами + `*_modified` флаги
  (проверяемые в C: room_type, room_hires, room_size, room_delay, room_left;
  room_refl выставляется reload'ом), `set_cvar_float(name, v)`.
- `DspProcessor` (все глобалы C: `rgsxdly`, `rgsxlp[10]`, `sxamod*`, `sxmod*`,
  `sxhires`, `speed`, `room_typeprev`, `idsp_room`):
  - `new`, `sx_init`/`SX_Init`, `sx_free`/`SX_Free`, `alloc_dsps`, `free_dsps`,
    `sx_reload_room_fx`;
  - `dly_free`, `dly_init` (формула `((int)(delay*speed)<<sxhires)+1`,
    delaysamples обязан быть выставлен до вызова — как в C);
  - `dly_check_new_stereo_delay_val`, `dly_do_stereo_delay`;
  - `dly_check_new_delay_val`, `dly_do_delay`;
  - `rvb_set_up_dly`, `rvb_check_new_reverb_val`,
    `rvb_do_reverb_for_one_dly`, `rvb_do_reverb`;
  - `rvb_do_amod` (room-LP сдвиг `rgsxlp` дословно, `room_mod` ветка FIXES);
  - `dsp_process(host,idsp,buf)` / `dsp_process_count(...,count)`,
    `dsp_clear_state`, `check_new_dsp_presets(host)`;
  - `sx_profiling` (512×10000) / `profiling_with(calls,samples)` → `ProfilingReport`.
- Математика настоящая: impulse-тесты на эхо моно/стерео-задержки (индекс
  440 для 0.01 c при 11k×2^2), хвост ревербера на 2204, AMod-LP/mod.

## Поведение C сохранено как есть (не «чинено»)

- `delaysamples` живой линии не обновляется в `DLY_CheckNewStereoDelayVal` и
  `RVB_SetUpDly` (обновляется только при init; кроссфейд ведёт выход).
- `RVB_DoReverbForOneDly`: модуляция при `if (!mod)` (не при истечении modcur),
  безусловный `--modcur`.
- `RVB_DoAMod`: сдвиг `rgsxlp` перемешивает L/R историю ровно как в C.
- `CheckNewDspPresets`: `> MAX_ROOM_TYPES` (не `>=`), ранний return только для
  повторного 0, `SX_ReloadRoomFX` ставит modified на `room_refl`, который
  никем не проверяется.
- `DLY_Free` чистит только указатель линии (остальные поля stale).
- Legacy AMOD-модуляция (`#ifndef XASH_DSP_FIXES`) в C вырезана препроцессором;
  в порту — приватный dead-code хелпер `rvb_do_amod_modulation_legacy`, не вызывается.

## NEEDS (внешнее / dedup)

- Реальные `Com_RandomLong`, `cls.key_dest == key_menu`, `s_listener.waterlevel`,
  регистрация cvar (`Cvar_Get` дефолты/имена) и команды `dsp_profile`,
  `Sys_DoubleTime` — за `DspHost`/`DspCvars`/`.elapsed()`; при дедупликации
  заменить на канон движка.
- Safety-отклонения только в UB-местах C: euclid-нормализация индексов линий
  вместо возможного OOB, `idsp_room == 29`/отрицательный — return вместо
  OOB-чтения `rgsxpre`, зажим `sxhires` в сдвиге, guard пустой второй
  реверб-линии (в C — null deref), `count > buf.len()` клампится в
  `dsp_process_count`. На валидных путях идентично C.
- `XASH_DEDICATED`-ветки нет (весь файл под `#ifndef XASH_DEDICATED`); порт —
  всегда клиентский вариант.
- `Z_Malloc` в C может возвращать незаполненную память — порт зануляет линии
  (детерминизм); на моно-задержке C всё равно делает memset в CheckNewDelayVal.

## Тесты

14 unit-тестов в `src/lib.rs`: таблица пресетов, clip, дефолты init, размер
линии по формуле, эхо mono/stereo импульса, хвост ревербера, AMod LP/mod,
dsp_off/menu/silence no-op, water-пресет 14, invalid room 29/-3, clear_state,
profiling (малый вызов), диапазон SimpleDspHost.
