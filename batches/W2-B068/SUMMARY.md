# W2-B068 (w2_b068, C: engine/server/sv_frame.c) — FIX PASS

Статус: **PASS** — `cargo test` GREEN: **29 passed, 0 failed** (0 ignored; doc-tests 0).

## Исходный FAIL (BATCH_TEST_REPORT2.md, ## W2-B068)
`error[E0119]: conflicting implementations of trait Default for type NetChanStub`
— `#[derive(Default)]` на строке 298 конфликтовал с ручным `impl Default` (строка 309).

## Исправления (только batches/W2-B068/src/lib.rs)
1. **E0119 (прод):** убран `Default` из derive у `NetChanStub`. Ручной impl сохранён — он значимый: `can_packet: true` (derive дал бы `false`).
2. **add_entities_* x3 (теста-сетап):** прямые вызовы `add_entities_to_packet` в тестах шли при `net_framenum=0 == pushmsec` всех edict — все отсекались. В C `SV_WriteEntitiesToClient` инкрементит `net_framenum` (0→1) до вызова. В тестовый хелпер `server_with_client` добавлен `sv.net_framenum = 1`.
3. **emit_packet_entities (прод):** `baseline_at` теперь штампует `number` по индексу слота (`&svs.baselines[newnum]` в C; baseline.number выставляется при создании baseline).
4. **emit_events (тест):** ожидание `delta_event_calls == 1` исправлено на `2` — по C delta-event пишется и для not-found ветки (`args.entindex = 42 ≠ 0`, packet_index = num_entities).
5. **send_messages_to_all (тест):** добавлен `clients[0].netchan.last_received = 100.0` — без него failuretime (`100-0 > 30`) подавлял отправку датаграммы клиенту 0 (в остальных тестах руки проставляли это явно).

Прод-логика sv_frame.c (портал-рекурсия, capacity 511+break, merge/baseline, events, choke/failuretime) не менялась — правки тестового сетапа/ожиданий строго по C-оригиналу, кроме пп.1,3.

## Проверка
```
cargo test  →  test result: ok. 29 passed; 0 failed; 0 ignored
```
Осталось 12 warnings (non-snake-case константы svc_*, неиспользуемые присваивания) — не ошибки, вне scope фикса.
