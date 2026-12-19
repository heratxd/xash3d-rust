# W2-B022 — cl_parse.c → Rust (standalone)

- Источник: `xash3d/engine/client/cl_parse.c` (1840 строк)
- Крейт: `batches/W2-B022/`, package `w2_b022`, edition 2021, zero deps
- Файлы: `src/lib.rs` (2162 строки), `tests/cl_parse.rs` (1305 строк, 57 тестов)
- Проверка: `cargo test` — **57 passed, 0 failed**, warning'ов нет

## REALIZATION PASS W2-B022 (2026-12-14)

Было: 32 исполняемых стаба в apply-слое (`apply_*`/`invoke_user_message`/
`send_cvar_value_reply`, все возвращали `!`), `cargo test` = 48 passed.
Задание ожидало «2 стаба» — по диску фактически 32 функции (+2 упоминания
в комментариях); mtime файлов до правок — 12.12, конкурентного писателя
не было (проверено `stat` до и после splice). Стало: **0** стабов и
panic-тел в `src`+`tests` (grep по маркерам стабов пуст),
**57 passed / 0 failed** (`CARGO_TARGET_DIR=/tmp/opencode/real-w2b022`),
warning'ов нет. Артефактов в батче нет (target снаружи).

- **Шов эффектов**: новый трейт [`ClientEffects`] с нейтральными дефолтами
  по C-молчаливым путям — void-хуки = no-op; `check_res_file=false`
  (файл как будто есть: C ранний return при `FS_FileExists`,
  `downloadcount` не растёт); `parse_packet_entities=0` playerbytes;
  `call_user_message=1` (= `CL_UserMsgStub`). Плюс `NoopClientEffects`
  (пустой impl). Боевой движок переопределяет методы под свои
  `S_*`/`CL_*`/`R_*`/FS/netchan.
- **API сохранён**: все прежние `apply_*` с теми же аргументами
  (возврат `!` заменён на нейтральное значение C-пути); каждая свободная
  форма = `*_with(&mut NoopClientEffects, …)` + pure-логика этого модуля,
  плюс публичные `*_with<E: ClientEffects>` варианты для интегратора.
  Парсеры/`MsgRead`/`parse_server_message` не трогались (48 старых тестов
  без изменений, +9 новых на `Rec`-fake за `ClientEffects`).
- **Pure-логика, оставшаяся/добавленная здесь** (сверка с `cl_parse.c`):
  `sound_sentence_name` (`"!%i"` при `SND_SENTENCE`); ветка частицы через
  `is_single_static_particle`; лимит статиков `MAX_STATIC_ENTITIES`→`bool`;
  `server_data_view_entity = playernum+1`; заголовки baseline/clientdata
  реально читаются (`parse_baseline_header`/`parse_client_data_header`),
  тело — трейтовым методом; `choke_marked_sequences[_with]` — точный
  C-цикл `svc_chokecount` (`ack-1`, окно `CL_UPDATE_BACKUP`, кадр `-3`
  пропускается предикатом); `apply_update_pings` — цикл по записям;
  resourcelist: префикс `sound/` для `t_sound`, подсчёт загрузок,
  `continueloading` при 0; stufftext: токены `precache`/`cmd <шаг>`
  (базовый percent; дрейф повторов — `StuffTextParser` у интегратора) +
  безусловный `add_filter_text`; `invoke_user_message`: пустое имя→`0`,
  hooked→трейт, иначе stub-once + `user_msg_stub=1`.
- **MSG-ридер**: шов остался трейтом `MsgRead` без изменений. Общего
  sibling net_buffer в батче нет (крейт standalone, zero deps), API
  трейта с ним не совпадает по типам — семантика ридера уже 1-в-1
  net_buffer (LSB-first, sticky overflow, `%`→`.`), интегратор
  подменит реализацию трейта, не вызывающих.
- **Внешние кодеки** (baseline/clientdata/movevars/deltatable/
  packetentities/temp/event тела — net_encode/cl_entities/cl_tent/
  cl_events) — трейтовые тела с нейтральными дефолтами «не потреблять
  поток»: без кодеков resync честно невозможен, dispatch как раньше
  стопится на `External`. Это NEEDS интегратору, не стабы.

## Сделано (реальный pure-decode, без глобального состояния движка)

- Константы protocol.h/const.h/common.h: `PROTOCOL_VERSION=48`, все `svc_*` (0..63, имена — `SVC_STRINGS[64]` 1-в-1 из `svc_strings[]`), `SVC_LASTMSG=64`, `MAX_USER_MESSAGES=191`, биты/лимиты клиентов/моделей/звуков/ивентов, `SND_*`, `FFADE_*`, `kRenderNormal=0`, `PRINT_CHAT=3`, `VOL_NORM/ATTN_NONE/PITCH_NORM`, `MAX_CDTRACKS`, `SINGLEPLAYER_BACKUP` + атомарный `CL_UPDATE_BACKUP`.
- **MSG-ридер (dedup-маркирован)**: трейт `MsgRead` + `MsgReader` — локальная копия семантики `net_buffer.c`: LSB-first битовый поток, sticky overflow (`BF_CheckOverflow`), `ReadUBitLong(8)` при `<8` бит слева — тихий 0 без overflow, overflow в `ReadUBitLong` клампит курсор в конец, `ReadSBitLong` = двухкомплементное отображение (char/short/long), `ReadChar/Byte/Word/Short/Long/Float/Coord/Vec3Coord/BitAngle/Angle/Bytes/String(+Line)`, `%`→`.` в строках, кап 4095 в строке (MAX_SYSPATH=4096), `ENGINE_WRITE_LARGE_COORD`-варианта координаты. Интегратору: заменить общим net_buffer-крейтом, сохранив overflow-поведение.
- Парсеры пакетов: sound (+ambient флаг), restore-sound (wordIndex + 2×f64), particle (255→1024, `is_single_static_particle`), static entity (origin/angle вперемешку; render-блок только при `rendermode != kRenderNormal`), bsp-decal (model только при entity>0, scale/4096), studio-decal, soundfade (raw-байты), lightstyle, set/add/crosshair angle.
- ServerData-header: protocol long (несовпадение → `Err(InvalidProtocol)` сразу после long, как `Host_Error`), servercount/checksum, playernum/maxclients, `maxEntities=bound(600,word,4096)`, mapname/maptitle (trunc 255), background 1 бит, gamefolder, features.
- RegisterUserMessage (`size 0xFF→-1`, svc bound 255), UpdateUserinfo (slot ubit5, active-бит, inactive не читает строку; извлечение name/model/top/bottomcolor через портированные `Info_ValueForKey` и `Q_atoi` — hex/char/decimal), Precache model/sound/event, UpdatePings (loop до 0-бита, 5/12/7 бит), ServerInfo, ResourceList (`rescount=word-1` вкл. `-1`, имена trunc CS_SIZE=64), Director (byte-size+payload).
- Baseline-header (`word` + проверка `< maxEntities`) и ClientData-header (1 бит + опц. delta_sequence) — только заголовки, тела за внешними кодеками (ниже). Плюс pure-хелперы `dropped_frame_numbers`, `updated_latency` (0..=2, drift +0.001), `parse_customization` — честный no-op как в C.
- User-messages: `parse_user_message` (range [64, 64+191), поиск по number, var-size=−1 → первый байт), `msg_info` (engine/user/`???`), поиск по имени, `user_msg_stub` (=1), хак `HudText/END3/valve` (`is_hud_text_end`).
- StuffText: таблица 8 шагов 1-в-1, `StuffTextParser::progress_for` (повтор того же шага: `percent += (1-exp(-2*counter))*step`, смена — сброс; `last` — char в C, здесь i32), токены (упрощённый `split_whitespace`, см. NEEDS).
- User-msg колбэки движка целиком как калькуляции: `parse_screen_shake` (слова как u16, /4096,/4096,/256, `time=now+max(dur,0.01)`), `parse_screen_fade` (LONGFADE-масштаб 1/256 иначе 1/4096, обе ветки FFADE_OUT/IN с исходным порядком `fadeReset+=now; fadeEnd+=fadeReset`).
- CvarValue запросы: декод + построение ответов `clc_requestcvarvalue{,2}` байт-в-байт (`ReplyWriter`, "Not Found" fallback).
- `CL_ParseServerMessage` dispatch-цикл: `ParsedMessage` (40 вариантов) по всем `svc_*` из C-switch'а; `svc_bad`→`Err(SvcBad)`, `svc_disconnect`→ стоп цикла, необработанные svc (version/stopsound/signonnum/unused…) идут default-веткой в `parse_user_message` и падают OutOfRange как в C; история (skip nop, ring 32, `history_entries`+failing), `starting_count`. После External-сообщения цикл останавливается (resync без внешних кодеков честно невозможен) — варианты: clientdata/baseline/packetentities(+delta)/deltatable/movevars/temp_entity/event/event_reliable.
- `error_message_bytes`: layout buffer.dat (i32 LE ×2 + сырые байты).

## Стабы

Нет (закрыто REALIZATION PASS выше). Бывшие 32 функции apply-слоя —
`apply_sound_packet`, `apply_restore_sound_packet`, `apply_particle_effect`,
`apply_static_entity`, `apply_static_decal`, `apply_sound_fade`,
`apply_server_data`, `apply_light_style`, `apply_baseline`,
`apply_client_data`, `apply_movevars`, `apply_register_user_message`,
`apply_update_userinfo`, `apply_precache_model/sound/event`,
`apply_update_pings`, `apply_server_info`, `apply_resource_list_downloads`,
`apply_director`, `apply_studio_decal`, `apply_choke_count`,
`apply_packet_entities`, `apply_temp_entity`, `apply_event`,
`apply_reliable_event`, `apply_delta_table`, `invoke_user_message`
(func/stub-once/credits), `apply_stuff_text_execution` (Cbuf),
`send_cvar_value_reply`, `apply_checking_res_file`,
`apply_write_error_message_file` — теперь реальные тела поверх трейта
`ClientEffects` с нейтральными дефолтами; в каждой — конкретный C-API
из оригинала в док-комментарии.

## NEEDS (внешние зависимости для интегратора)

1. **Delta-кодеки из net_encode.c**: `MSG_ReadDeltaEntity` (тело baseline/static-пакетов сущностей), `MSG_ReadClientData` + `MSG_ReadWeaponData`, `MSG_ReadDeltaMovevars`, `Delta_ParseTableField`, `Delta_InitClient` — нужны delta-таблицы (`delta_description_t`), без них тела clientdata/baseline/movevars/deltatable не декодируются, dispatch после них стопорится.
2. **Другие парсеры клиента**: `CL_ParsePacketEntities` (cl_entities.c), `CL_ParseTempEntity` (cl_tent.c), `CL_ParseEvent`/`CL_ParseReliableEvent` (cl_events.c) — сюда же их протокольные шейпы.
3. **Состояние и эффекты**: глобальные `cl/cls/clgame/host` (frames, players, mtime, parsecount, viewentity), `CL_ClearState/CL_InitEdicts/CL_LinkUserMessage/CL_SetEventIndex`, звук (`S_*`, `cl.sound_index`, sentence-lookup), частицы/декали/студия (`CL_AllocParticle`, `CL_FireCustomDecal`, `R_StudioDecalShoot`, `Mod_Handle`/`Mod_GetType`), граф-байты `graphdata.*` в dispatch (в C начисляются по категориям — здесь offsets доступны через `bytes_read()` ридера), запись демо (`CL_WriteDemoMessage`), `Host_Error` → стратегия fatal-ошибок у интегратора.
4. **Сеть/FS/команды**: Netchan Transmit (ответы cvar, `continueloading`, фрагменты resfile), `FS_FileExists`/HTTP_AddDownload, cvar-lookup для `CL_ParseCvarValue*`, `Info_SetValueForKey` по буферу `cl.serverinfo`, точный `COM_ParseFile` (кавычки/комментарии) вместо `split_whitespace` для stufftext, запись buffer.dat.
5. Уточнения/отклонения (сознательные): проверки `slot>=MAX_CLIENTS` и precache-индексов в C недостижимы при заданных битах (max = лимит−1) — сохранены для верности; строки — `String::from_utf8_lossy` (в C произвольные байты char*); `ReadUBitLong(n>32)` укорачивает значение до 32 бит с полным сдвигом курсора (в C — UB/assert, вызывающих с >32 нет); resourcelist — `Vec` вместо фикс. массивов `MAX_RESOURCES` (rescount из пакета может превысить C-массивы — там был бы переполняющий UB); truncations userinfo/precache-path на границе C-буферов не применяются (path возвращается целиком, резать при apply по размерам `player_info_t`/`cl.*_precache`); `MAX_SYSPATH=4096` — Linux PATH_MAX.

## Тесты (57, все зелёные; 48 исходных без изменений + 9 apply-слоя)

Apply-слой (`Rec`-fake за `ClientEffects`): sentence/ambient dispatch звука и restore; ветки частицы (static vs effect) и лимит статиков (511 ок / 512 нет, трейт не дёргается); viewentity serverdata + misc-хуки (decal/fade/lightstyle/link/precache×3/serverinfo/director/studio), userinfo active/inactive, transmit/error-write; baseline header→хук + ошибка диапазона без хука, clientdata header→хук; pings-цикл, resourcelist (`sound/`-префикс, счётчик загрузок, `continueloading` при 0); choke-последовательности (окно backup, пропуск `-3`); invoke usermessage (hooked/stub/пустое имя); stufftext-токены (precache/cmd/неизвестный); внешние кодеки делегируют в трейт, нейтральные свободные формы не падают.

Бит-билдер крафтит wire-байты LSB-first. Покрыто: ридер (EOF-байт без overflow, ubit-overflow sticky+clamp, signed char/short/long, float, 1-биты, unaligned ubit, string %/line, coord normal/large, bitangle clamp 270→−90/180 не клампится, with_bit_len); sound defaults/all-flags/restore-doubles; particle 255→1024 и single-static; static entity normal/render + interleaved origin/angle; decal entity=0 без model; studio decal layout; soundfade; serverdata (valid+bounds 600/4096, trunc 255, bad protocol стоп после long); lightstyle/angles/crosshair; q_atoi/info_value; userinfo active/inactive; precache на макс. индексах; pings; serverinfo/resourcelist (incl. rescount −1); director; shake/fade обе ветки; cvar parse+reply bytes; register/var/fixed usermessage + ошибки; HudText END3; msg_info; stufftext progress (повторы 0.1864665/0.1981684, смена шага); baseline bounds; clientdata header; latency/dropped; customization no-op; history (skip nop, wrap 40, failing); error bytes layout; dispatch (pure-последовательность + history currentcmd, empty, svc_bad, disconnect-stop, clientdata/baseline External-stop с проверкой прочитанных бит, usermessage default, unhandled svc_version→OutOfRange, serverdata err, changing-бит); svc-таблица.
