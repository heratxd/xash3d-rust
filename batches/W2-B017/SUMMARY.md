# W2-B017 — `xash3d/engine/client/cl_frame.c` (1377 строк) + FIX PASS + REALIZATION PASS

Порт в standalone crate `w2_b017` (edition 2021, ZERO deps, `#![forbid(unsafe_code)]`).
Трогалась только `batches/W2-B017/`. Движковые вызовы — трейты `FrameHooks`/`PacketSource`
с нейтральными дефолтами; types dedup локально.

## REALIZATION PASS: 39 `todo!()` в `src/lib.rs` → 0

Чистая клиентская логика (тайминг/фильтр, интерполяция, секвенирование разбора
packet-entities) была настоящей уже в порте; realization закрывает только швы.
Все `todo!()` заменены нейтральными дефолтами самих трейтов, значения подобраны
по C-вызывающим (success-путь/NULL-путь cl_frame.c):

| Шов | Нейтральный дефолт | Почему (C) |
|---|---|---|
| `PacketSource::read_word/read_byte` | `0` | терминатор списка сущностей в циклах parse/flush |
| `check_overflow` / `bytes_read` | `false` / `0` | пустой поток не переполняется, байтов не читает |
| `read_delta_entity` | `(true, old ∪ {number:newnum})` | C-пролог `MSG_ReadDeltaEntity`: `*to=*from; to->number=number`, remove-битов нет |
| `mod_handle` / `mod_for_name` | `None` | mod не найден = NULL в C |
| `mod_get_type` | `ModelType::Bad` | неизвестный index; в `delta_entity` ветка `_ => {}` |
| `is_in_menu` / `is_viewent` | `false` | мир-путь рендера; muzzleflash не сбрасывается |
| `game_add_entity` / `r_add_entity` | `true` | success C-вызывающих (`if (!…) return false`) |
| `random_long(min,max)` | `min.min(max)` | детерминированная нижняя граница диапазона |
| `trace_line` | `{allsolid:false, fraction:1.0}` | C no-hit трейс; `set_ideal_pitch` выходит по dropoff, pitch не трогает |
| `trace_ground_for_slerp` | `None` | нет платформы; SLERP-STEP ветку пропускает |
| все void-хуки (консоль, demo, game DLL, свет/частицы/трейлы, `cam_think`…) | no-op | side-effect швы движка |
| `host_error` | `panic!` (был и остался) | как C `Host_Error` — не стаб |

API сохранён: `TodoHooks`/`TodoPacketSource` остались (пустые impl'ы трейтов),
плюс нейтральные алиасы `NeutralHooks`/`NeutralPacketSource`. Два теста стабов
(`todo_hooks_panic_on_engine_calls`, `todo_packet_source_panics`) переписаны в
`neutral_hooks_defaults` и `neutral_packet_source_defaults_and_parse_smoke`
(дефолты каждого хука + end-to-end `parse_packet_entities` на пустом источнике:
`playerbytes=0`, клиент активируется, frame valid). Остальные 48 тестов без изменений.

Проверка (target вне батча, артефакты убраны):

```
CARGO_TARGET_DIR=/tmp/opencode/real-w2b017 cargo test
# 50 passed; 0 failed (+ 0 doc-tests) — GREEN
grep -rn 'todo!\|unimplemented!' src tests   # пусто
```

До realization: 39 `todo!()` в `src/lib.rs` (5 в `PacketSource`-impl, 34 дефолта
`FrameHooks`), `cargo test` = 50 passed только за счёт того, что два теста ожидали паники.

## FIX PASS: 43 passed / 7 failed → 50 passed / 0 failed

Все 7 падений — **ошибки тестов, код `src/lib.rs` не менялся**: по каждой ветке
Rust совпадает с C-семантикой `cl_frame.c` (сверено построчно), тест ожидал другое.
Правки только в `tests/frame.rs`, каждая с комментарием `FIX (vs C ...)`.

| Тест | Вердикт / причина (C) | Правка теста |
|---|---|---|
| `find_interpolation_updates_cases` | C:124-138: при t=4.0 цикл на i=1 находит `at=ph[2]=2.0 < 4.0` → пара (3,2), `extrapolate=false`. `true` только если такой записи нет (пустой слот раньше) | ожидание `(true,3,2)` → `(false,3,2)` |
| `interpolate_model_midpoint_and_too_early` | C:303: `VectorIsNull(ph1.origin) && !VectorIsNull(ph0.origin)` → copy ph0 + `false` ДО интерполяции. В сетапе ph[1].origin был `[0,0,0]` | ph[1].origin=`[2,0,0]`, середина 6.0 вместо 5.0 |
| `interpolate_model_equal_times_copies_newer` | C:303 (null-ветка) идёт раньше C:310 (`t2==t1`); ph[1].origin=`[0,0,0]` давал `false` | ph[1].origin=`[4,0,0]` → доходит до `t2==t1`: copy ph0, `true` |
| `update_entity_fields_slerp_step_ground_platform` | Две причины: (1) C:279-280 гейт `delta_sequence<1` → `true` до extrapolate-проверки, тест его не ставил; (2) та же null-ветка C:303 на второй сущности | `cl.delta_sequence=5`; ph[1].origin=`[2,2,2]` → origin `[2,0,6]` (середина 6 минус delta платформы 4/6, z не применяется) |
| `delta_entity_unchanged_copy` | C:886-890: счётчик пишется в `frames[parsecountmod]`; при parsecount=42, backup=16 → `42&15=10`, тест смотрел `frames[0]` | ассерт на `frames[cl.parsecountmod]`, плюс `frames[0]==0` |
| `flush_entity_packet_discards_and_invalidates` | C:940: `cl.frames[cl.parsecountmod].valid=false`, тест ставил/смотрел `frames[0]` | valid на `frames[parsecountmod]` |
| `delta_entity_newent_and_nointerp_prevstate` | C:886-887,898,922: `messagenum=parsecount`, `msg_time=mtime[0]` штампуются ДО копирования в prevstate/curstate; тест сравнивал с unstamped `st` | ожидание = `st` + `messagenum=42, msg_time=3.5` |

## Проверка

```
cargo test --test frame   # 50 passed; 0 failed
cargo test                # 50 passed (tests/frame.rs) + 0 doc-tests; GREEN
```

До фикса: `43 passed; 7 failed` (центральный `--test frame`). Новых/удалённых тестов нет — те же 50 имён.

## Остающееся (не стабы)

- Движковые швы остались трейтами `FrameHooks`/`PacketSource` с нейтральными дефолтами (см. REALIZATION PASS выше): боевой движок переопределяет сеть/рендер/game DLL по-настоящему.
- Типы помечены `dedup` — интегратору сводить с общими движковыми типами.
- Pre-existing warning `unused_assignments` на инициализации `newnum` в `parse_packet_entities` (stale-newnum квирк сохранён сознательно) — не трогался.
