# W2-B016 — `xash3d/engine/client/cl_events.c` (513 строк)

Порт клиентской системы событий в standalone crate `w2_b016` (edition 2021, `#![forbid(unsafe_code)]`; зависимости — только path-dep `w1_b042`, см. REALIZATION). Только `batches/W2-B016/`.

## API done (13/13 функций C — реальная логика, методы `ClientEvents`)

| C | Rust | Что делает |
|---|---|---|
| `CL_ResetEvent` | `reset_event(&mut EventInfo)` (+ свободная `reset_event`) | полный ноль |
| `CL_SetEventIndex` | `set_event_index(name, i32) -> bool` | пустое имя — игнор; поиск по плотному массиву до первого `None` (break); case-insensitive |
| `CL_EventIndex` | `event_index(name) -> u16` | поиск с 1, пока precache непуст (разрыв останавливает), 0 если нет |
| `CL_IndexEvent` | `index_event(u16) -> Option<&str>` | `None` при `>= MAX_EVENTS` |
| `CL_RegisterEvent` | `register_event(lastnum, name, Option<EventHook>) -> bool` | `>= MAX_EVENTS` — D_ERROR-лог; существующий слот затирается (index=0), имя усечено до `CS_SIZE-1` |
| `CL_FireEvent` | `fire_event(&EventInfo) -> bool` | `index==0` → false; trace-лог; `true` только при вызове хука; "not precached"/"not hooked" в лог |
| `CL_FireEvents` | `fire_events()` | пропуск пустых и отложенных (`fire_time != 0 && > time`), fired + безусловный reset слота |
| `CL_FindEmptyEvent` | `find_empty_event() -> Option<usize>` | первый слот `index==0` |
| `CL_FindUnreliableEvent` | `find_unreliable_event() -> Option<usize>` | первый не-(занят&&reliable); пустой слот тоже возвращается (quirk оригинала) |
| `CL_QueueEvent` | `queue_event(flags, index, delay, &args) -> Option<usize>` | unreliable при полной очереди отбрасывается; reliable вытесняет unreliable; `fire_time = delay != 0 ? time+delay : 0` |
| `CL_ParseReliableEvent` | `parse_reliable_event(reader, decoder)` | индекс (10 бит), delay-bit+word/100, delta, добивка null-векторов из энтити, очередь `FEV_RELIABLE\|FEV_SERVER` |
| `CL_ParseEvent` | `parse_event(reader, decoder)` | до 32 событий (5 бит): packet_ent (12 бит) + опц. delta, slot `(first_entity+packet_ent) % num_client_entities`, override-ветвления 1-в-1 (локальный predicted — viewangles, не-predicted — `-pitch*3/yaw/0` из state, frame origin/velocity локальному; другой клиент — restore углов + добивка origin/velocity), delay последним битом |
| `CL_PlaybackEvent` | `playback_event(flags, u16, delay, Option<origin>, Option<angles>, f1,f2,i1,i2,b1,b2) -> bool` | проверки index/FEV_SERVER/precached; `flags \|= FEV_CLIENT`, сняты `FEV_NOTHOST\|FEV_HOSTONLY\|FEV_GLOBAL`; delay<0→0; entindex=`playernum+1`; null/None origin→predicted, angles→viewangles; velocity=predicted; ducking=`usehull==1`. Параметр `pInvoker` в C не используется — опущен |

Свободные помощники (реальные): `vector_is_null`, `bound`, `restore_viewangles`, `fill_null_vectors`. Заполнение precache — `set_precache(index, name)` (в C заполняется вне файла).

## Типы (dedup, локально в crate)

- `EventArgs` (`#[repr(C)]`) — dedup `event_args_t` (`common/event_args.h`); `EventInfo`/`EventState` — dedup `event_info_t`/`event_state_t` (`world.h`); `UserEvent` + `EventHook = Box<dyn FnMut(&EventArgs)>` — dedup `cl_user_event_t`/`pfnEventHook` (`client.h`); `EntityStateSnapshot` — dedup нужных полей `entity_state_t`/`cl_entity_t.curstate`.
- Константы: `MAX_EVENTS=1024`, `MAX_EVENT_BITS=10`, `MAX_ENTITY_BITS=12`, `MAX_EVENT_QUEUE=64`, `CS_SIZE=64`, `FEV_*` (7), `FEVENT_*` (2), `PITCH/YAW/ROLL`.
- `ClientEvents` — dedup нужных полей `cl`/`clgame`/`cls`: очередь, precache, `user_events`, `time`, `trace_events`, `playernum`, `maxclients`, `viewangles`, frame-client origin/velocity, predicted origin/velocity/usehull, `is_predicted`, `first_entity`, `num_client_entities`, `packet_entities`, `entities`.

## Stub

- Декодер событий реализован адаптером над `w1_b042` — см. REALIZATION ниже. `TodoDeltaDecoder`/`IdentityDeltaDecoder` — нейтральный identity (`*to = *from`, поток не читает), без `todo!`/`panic!`.
- `MsgDev` → `ClientEvents::logs: Vec<String>` (запись, без печати); trace-формат сохранён (`^3EVENT ... TRUE/FALSE`).
- `BitReader` — trait (dedup `BF_ReadUBitLong/BF_ReadOneBit/BF_ReadWord` по `sizebuf_t`); реализация для `w1_b042::Sizebuf` — в адаптере (REALIZATION).

## NEEDS (интегратору)

1. Интегратору: передать реальный текст `delta.lst` (секция `event_t`) в `NetEncodeDeltaDecoder::new(script)` — адаптер и `BitReader for Sizebuf` готовы; на клиенте альтернатива — `from_state` с полями, пришедшими по `svc_deltatable`. Пустой скрипт даёт только авто-поля `velocity[0..2]`.
2. Заполнение полей `ClientEvents` из живого `cl`/`cls`/`cl.frame`/`cl.predicted` перед кадром: precache (ресурсы), `entities`/`packet_entities`-снимки, `time`, cvar `cl_trace_events`, predicted/viewangles.
3. Вывод логов вместо `logs` (консоль/log движка) по месту вызова.
4. Dedup-сведение типов `EventArgs`/`EventInfo`/`EventState`/`UserEvent`/`EntityStateSnapshot` с общими crate-типами движка.
5. Отклонения ради безопасности (в C — UB/OOB), задокументированы в коде: `playback_event` отбраковывает `eventindex == MAX_EVENTS` (C: проверка `> MAX_EVENTS` пропускает в `precache[MAX_EVENTS]`); precache-имя в trace/fire клампится к `MAX_EVENTS-1`; `register_event` отбраковывает `lastnum > MAX_EVENTS`; guard при `num_client_entities <= 0`; `rem_euclid` вместо C `%` для теоретически отрицательной суммы.

## Проверка

`cargo test` зелёный: 34 теста в `tests/port.rs` — константы/хелперы, reset, precache-gap, регистрация (replace/max/truncate), set-index (blank/None-gap), очередь (delay, unreliable-drop, reliable-evict, quirk find-unreliable), fire (zero/not-precached/not-hooked/trace/delayed), parse reliable/event (null-fill, modulo-slot, локальный predicted/not-predicted, другой клиент, quirk без state, multi/zero), playback (defaults/flag-fixup, explicit, все reject'ы), identity-декодер (копия без чтения потока), адаптер w1_b042 (реальный roundtrip через `parse_reliable_event`, guard неинициализированной таблицы, пустой скрипт → velocity-only).

## REALIZATION (W2-B016 cleanup)

- Было: 1× `todo!()` в `TodoDeltaDecoder::read_delta_event` (`MSG_ReadDeltaEvent` вне файла) + `should_panic`-тест на нём; 31 тест.
- Сосед `batches/W1-B042` (`w1_b042::DeltaState::MSG_ReadDeltaEvent(&self, &mut Sizebuf, &[u8], &mut [u8])`) подходит: `EventArgs` поле-в-поле идентичен локальному (size/align/все 12 офсетов — compile-time const-assert в `src/lib.rs`), `Sizebuf::BF_Read*` маппится на `BitReader` 1-в-1.
- Добавлен path-dep `w1_b042 = { path = "../../batches/W1-B042" }` и адаптер: `NetEncodeDeltaDecoder` (`new(script) -> Result<_, String>` — `Delta_Init` текстом `delta.lst` + пометка `event_t` активной, как `Delta_InitClient`; `from_state`/`state`/`state_mut`/`event_table_ready`) реализует `DeltaEventDecoder<w1_b042::Sizebuf>`; байт-слайс-интерфейс w1_b042 ↔ `EventArgs` — безопасная LE-конверсия по `offset_of!` (`#![forbid(unsafe_code)]` сохранён, transmute не нужен).
- Guard вместо sibling-паники: если таблица `event_t` не инициализирована — identity-копия `*to = *from` без чтения потока (сам w1_b042 там `table_or_panic`).
- `TodoDeltaDecoder` — больше не stub: нейтральный identity-декодер (имя и конструкция значением сохранены), плюс явный `IdentityDeltaDecoder` тем же телом. `todo!`/`panic!`/`unimplemented!` в `src/` и `tests/` не осталось; публичный API прежний (`parse_*` сигнатуры не тронуты), `should_panic`-тест заменён identity-тестом + 3 адаптерными.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b016 cargo test` — 34 passed / 0 failed (было 31); повторно подтверждено с `CARGO_TARGET_DIR=/tmp/opencode/real-w2b016c` — 34 passed / 0 failed.
