# W2-B064 — `xash3d/engine/server/sv_client.c` (3699 строк) → Rust (crate `w2_b064`)

PASS 3 (DELTA NETCODE): `cargo test` GREEN — **23 passed, 0 failed, 0 ignored** (0 doc-тестов).
Трогалась только `batches/W2-B064/`. Crate: `Cargo.toml` (package `w2_b064`, edition 2021,
**0 зависимостей**), `src/lib.rs` (~5100 строк, `#![forbid(unsafe_code)]`), тесты — unit в `src/lib.rs`.
См. раздел «DELTA NETCODE» ниже.

## API портировано (REAL)

Серверное управление клиентами (`Server`, `sv_*` методы, ~79 функций `fn sv_*`):
connectionless-пакеты и rcon/redirect, connect-хэндшейк (challenge reuse по адресу,
пароль, версия протокола, local-подключение), парсинг userinfo (dup-имена, rate/msg/hltv,
penalty-гейты быстрых обновлений), спавн (`new`/`begin`, отказ game DLL → drop клиента),
signon-последовательность (ресурсы, модели/звуки/события, lightstyles, usermsg, deltainfo,
baselines, movevars), парсинг `clc_*` сообщений клиента (move+checksum, userinfo, delta,
stringcmd, resourcelist, cvar-replies), drop/disconnect и fakeconnect, запросы
status/info/netinfo/TSource, математика ping и timebase (`SV_CalcPing`, `SV_EstablishTimeBase`,
`SV_CalcClientTime`), ent-инструменты (`ent_fire`/`ent_find`), heartbeat и `SV_RefreshUserinfo`.
Битовая запись/чтение — локальный `BitBuf`/`BitReader` (LSB-first, `sizebuf_t`/`BF_*`).

## DEDUP (локальные минимумы, заменить общими при интеграции)

Все помечены `dedup:` в `src/lib.rs`: константы `protocol.h`/`common.h`/`server.h`/`netchan.h`;
`NetAddr` ← `netadr_t`; `Challenge` ← `challenge_t`; `ClientFrame` ← `client_frame_t`;
`UserCmd` ← `usercmd_t`; `ResourceList` ← `resourcelist_t` (Vec вместо фиксированных массивов);
`Lightstyle` ← `lightstyle_t`; `UserMessage` ← `sv_user_message_t`; `EntView` ← подмножество
`entvars_t`; `Redirect` ← host redirect state (`rd_*`); `ServerConfig` ← cvar-бандл из `sv_client.c`;
`SvClient` ← `sv_client_t` (поля netchan сплющены, `frames` — Vec); `BitBuf` ← `sizebuf_t`/`BF_*`.

## STUB / NEEDS (интеграция у оркестратора)

- Эффекты вне `sv_client.c` (game DLL колбэки, BSP-trace, delta encode/decode, FS, исполнение
  команд, master-server/plumbing пакетов) — за трейтами `Transport` (netchan/`NET_*`) и
  `EngineHooks` (`svgame.dllFuncs`/`physFuncs` + FS/Mod/`SV_*`); при слиянии подключить настоящие.
- Заменить dedup-типы общими (`server.h`/`protocol.h`/`netchan.h`), сохранив сигнатуры.

## FIX PASS (W2-B064, E0502 из BATCH_TEST_REPORT2.md)

Ошибка лога: `src/lib.rs:1578` — `cannot borrow *self as immutable because it is also borrowed
as mutable` на `for cl in self.clients.iter_mut().take(self.maxclients())` в `SV_RefreshUserinfo`:
`iter_mut()` мутабельно заимствует `self.clients`, а аргумент `.take(...)` в той же цепочке
вызывает `self.maxclients()` (иммутабельный borrow всего `*self`).

Фикс (уже присутствует в текущем файле, перепроверен; семантика не изменена) — вынос подсчёта
**до** цикла, `src/lib.rs:1580-1581`:

```rust
let n = self.maxclients();
for cl in self.clients.iter_mut().take(n) {
```

`maxclients()` читает только `cfg.maxclients` и за время цикла не меняется (тело лишь ставит
`sendinfo = true` клиентам в состоянии `>= Connected`), поэтому поведение то же, что в C.
Прочие ошибки из хвоста лога (`E0308`/`E0599`/`E0407` при сборке lib-тестов) в текущем файле
отсутствуют — крейт компилируется целиком; дополнительных правок не потребовалось.

## Тесты

`CARGO_TARGET_DIR=/tmp/w2_b064_verify cargo test`: **18 passed, 0 failed, 0 ignored**, 0 doc.
Покрыто: calc ping/client time, challenge reuse, connectionless+rcon, direct connect
(local/версия/пароль/challenge), drop+fakeconnect, ent fire/find, id-строки, полный signon
(`new`/`begin`), resource list parse/append, redirect begin/print/end, `new` отклонён игрой,
client message (stringcmd/плохой), parse move (checksum fail), wildcard/info хелперы,
status/info/TSource, userinfo penalty-гейты и dup-имена.
Остался 1 предсуществующий warning (`self.time = self.time`, `src/lib.rs:1627`, dead_code) — не трогался.

## DELTA NETCODE

`cargo test` GREEN — **23 passed, 0 failed, 0 ignored** (0 doc-тестов; было 18).
`grep todo!` по `src/lib.rs` — пусто (все 5 `todo!` трейтовых дефолтов убраны).
Трогалась только `batches/W2-B064/`; фасад (skeleton crate / `xash3d-rs`) не тронут.

### Что сделано по каждому todo!

1. **SV_Move trace (`trace_move`)** — шов интегратора (C: `SV_Move` в
   `sv_world.c`, вызывалась из `SV_GetCrossEnt` в `sv_client.c`).
   `todo!` заменён на вызов трейта с нейтральным дефолтом: `TraceRes { ent: None, endpos: to }`
   (пустой мир, луч не ограничен) — без паники и без придуманного мира;
   интегратор обязан переопределить реальным BSP-trace (`SV_Move(start, 0, 0, end, 0, ent)`).
2. **`MSG_ReadDeltaUsercmd`** — реальный декод 1-в-1 (net_encode.c):
   `*to = *from` + `Delta_ReadField` по полям. Декоратор-хелперы
   `write_bit_long`/`write_sbit_long`/`read_bit_long`/`read_sbit_long`/
   `read_bit_angle`/`read_float`/`read_string_bytes` на `BitBuf`/`BitReader`
   (signed = low n-1 бит + sign последним, как `BF_WriteSBitLong` в
   `net_buffer.c`). Поля/биты/мультипликаторы берутся из активной таблицы
   `delta_fields("usercmd_t")` (см. NEEDS ниже).
3. **`MSG_WriteDeltaMovevars`** — реальный encode: байт `svc_deltamovevars` +
   per-field `Delta_WriteField`; без изменений — `seek_to_bit(start)` + `false`
   (C `BF_SeekToBit`). `SV_FullUpdateMovevars` теперь шлёт
   `nullmovevars → Server.movevars` (добавлено поле `Server::movevars`).
4. **`MSG_WriteDeltaEntity`** — реальный encode (net_encode.c:1736): remove
   (word number + 2-bit type 2/1), заголовок (word + alive 0 + entityType-bit),
   таблица по `entityType` (NORMAL → player ? player_t : entity_state_t;
   BEAM → custom), `!force && !changes` → rewind. `SV_Baselines_f` передаёт
   `Server::baseline_states[start]` (добавлено параллельное хранилище
   `entity_state_t`; старый `baselines: Vec<i32>` оставлен для совместимости,
   `None` → синтез из `ents[start]`).
5. **`Delta_WriteTableField`** — реальное тело (net_encode.c:470):
   `svc_deltatable` + tableIndex(4) + nameIndex(8) + flags(10) + bits-1(5) +
   multiplier-presence-bit/float + post-presence-bit/float. `nameIndex` —
   индекс в статических `*_fields[]` (`CMD_FIELD_NAMES` 16 / `PM_FIELD_NAMES` 31 /
   `ENT_FIELD_NAMES` 91 / `EV` 18 / `WD` 22 / `CD` 56, `delta_name_index`).
   Плюс read-туллиб `delta_parse_table_field` (C `Host_Error` → `Err`, без паники).

Ядро — `delta_compare_field` / `delta_write_field` / `delta_read_field` /
`delta_clamp_integer_field` / `q_rint` (net_encode.c; FLOAT/ANGLE сравнивают
сырые float-биты, TIMEWINDOW_* — битовый паттерн округлённой разницы).
Структуры-носители добавлены в батч: `Movevars` (pm_movevars.h, `#[repr(C)]`),
`EntityState` (entity_state.h, `#[repr(C)]`), `UserCmd` получил `#[repr(C)]`;
сериализация в little-endian байты — вручную, без unsafe (`#![forbid(unsafe_code)]`
сохранён; `offset_of!`).

### NEEDS (интегратор)

- **Таблицы берутся из DLL/`delta.lst`, не из этого файла.** В C активные
  поля/flags/bits/multipliers для `usercmd_t`/`entity_state_*`/`event_t`/
  `clientdata_t`/`weapon_data_t` задаёт игровой `delta.lst`
  (`Delta_InitFields` + `Delta_AddEncoder` из game DLL); хардкода в C нет
  (кроме `movevars_t` в `Delta_Init` и `event_t.velocity` в `Delta_InitFields`).
  Здесь дефолт `delta_fields(table)` = `builtin_delta_fields()`:
  movevars — точная копия C-хардкода (31 поле, zmax 16/18 бит по
  `large_coord`); usercmd/entity — HLSDK `delta.lst`-подобные дескрипторы
  (16/91 полей), у которых общие поля round-trip точно, но точный набор/
  биты/мультипликаторы HLFX/valve расходятся с реальным `delta.lst` игры.
  Интегратор обязан переопределить `EngineHooks::delta_fields` таблицами из
  игрового `delta.lst` (и при `customEncode = gamedll` — колбэки
  `Delta_AddEncoder`, здесь не портированы: custom encode не вызывается,
  все поля активны, как `Delta_CustomEncode` без userCallback).
- Точная спека хука при таблицах из DLL: `delta_fields("usercmd_t"|"movevars_t"|"entity_state_t"|"entity_state_player_t"|"custom_entity_state_t") -> Vec<DeltaField>`
  в порядке `DEFINE_DELTA` из `delta.lst`; поля без carrier-структуры в батче
  (`event_t`/`clientdata_t`/`weapon_data_t` — нет носителей) возвращают пустой
  список (в C такой use = `Host_Error`, здесь — no-op, без паники).
- `trace_move` дефолт нейтральный (см. п.1); реальный `SV_Move` — интегратор.
- `write_delta_entity` legacy-сигнатура (base number) резолвит стейты через
  `delta_entity_from`/`delta_entity_to`/`delta_max_entities` (дефолт: пустой
  стейт с номером базы, 4096); C-вариант — `write_delta_entity_states` /
  `write_msg_delta_entity` с явными `from`/`to`.

### Тесты (DELTA NETCODE)

`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064delta cargo test`:
**23 passed, 0 failed, 0 ignored**, 0 doc; осталось 1 предсуществующее
warning (`self.time = self.time`).

- baseline до правок: **18 passed, 0 failed, 0 ignored**.
- новые (5): `delta_usercmd_roundtrip` (write→read, ANGLE-квантование 16 бит,
  float*8.0 exact на 1/8, unchanged = 16 нулевых бит),
  `delta_movevars_roundtrip_and_rewind` (svc-байт, waveHeight C-квirk 16/8 → 4.0,
  skyName string, fog_settings 32 бита, rewind при no-change),
  `delta_entity_roundtrip` (заголовок word+alive, origin/modelindex/health,
  rewind без force, remove type 2, bad number), `delta_table_field_roundtrip`
  (svc_deltatable, msec/table 2, waveHeight mult 16/post 8, out-of-range = пусто),
  `delta_trace_and_signon_baselines` (нейтральный trace без паники,
  полный `sv_delta_info_f` → `sv_baselines_f` с реальными байтами).
- старый `parse_client_move_good_and_checksum_fail` переписан на настоящий
  delta-блок (16 нулевых changed-битов usercmd) — семантика та же.

## REMAINING audit+fix (2026-12-19)

Инвентарь: `grep todo!/unimplemented! src` = 0; `trace_move` дефолт —
нейтральный (пустой мир). Закрыто (entity-половина `SV_Move`):
`Server::trace_move_local` — slab-clip сегмента по solid-AABB
(`hooks.trace_ents()`, дефолт пустой → `self.ents`), скипы C
`SV_ClipToLinks` (passedict, SOLID_NOT/TRIGGER, owner-пары, zero-size
touch против sized passer; `t==0` не хит), `combine_trace` (ближний хит
выигрывает, tie → hook). `sv_get_cross_ent` теперь находит ent даже при
нейтральном hook-трейсе. Попутно исправлены константы: `SOLID_TRIGGER`
был 2 (верно 1, const.h:87), добавлены `SOLID_BBOX=2/SLIDEBOX=3/CUSTOM=5`.
+2 теста. Осталось (интегратор): BSP/world-0 трейс (`SV_ClipMoveToEntity`
по hulls), area-tree/`SV_ClipToLinks` рекурсия, `MOVE_*`-типы/`FMOVE_*`
флаги, monsterclip/groupinfo/pfnShouldCollide фильтры — периметр
движка; `trace_move`-дефолт нейтрален намеренно.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-b064rem3 cargo test` —
`25 passed; 0 failed; 0 ignored` (+0 doc).

## BSP TRACES

Baseline до: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064bsp cargo test` —
**GREEN, 25 passed / 0 failed** (+0 doc).

Реализовано поверх того же hull, что и W2-B069 (public API W2-B074
`BspHullWorld`/`PlayerHullWorld`, загрузчик W2-B054; W2-B074 не тронут):
`BspTraceHook` — `EngineHooks` с реальным `trace_move` по hull0 мира:
конструкторы `new(BspHullData)` (точка, бокс 0) и
`from_brush_model(&BrushModel)` (planes + hull0-clipnodes,
firstclipnode = `submodels[0].headnode[0]`), метод
`point_contents` (`SV_PointContents`). Хит мира → `TraceRes{ent:
Some(0), endpos}`; промах → `ent: None, endpos=to`. Entity-половина
`SV_Move` (local AABB + combine) прежняя; `sv_get_cross_ent` работает
и с нейтральным хуком (прежний тест), и с BSP-хуком (новый тест).
Нейтральный дефолт трейта сохранён для пустого мира. В Cargo.toml
добавлены path-deps `w2_b074` + `w2_b054`.

Тесты (+2 unit, +1 integration):
- `bsp_hook_traces_flat_floor_and_contents` — синтетический пол z=0:
  трейс вниз `ent=Some(0)`, endpos.z≈0; вверх — промах; contents
  ниже −2, выше −1.
- `bsp_hook_cross_ent_floor_and_entity` — взгляд вниз на BSP-пол →
  `Some(0)` (мир); взгляд горизонтально → ent2 по entity-половине.
- `tests/bsp_cross_ent.rs` (живой, skip без BSP): awp_lego_2, глаз
  спавна [-352,-992,92] вниз → дословно:
  `live hull0 trace down: ent=Some(0) endpos=[-352.0, -992.0, 0.03125] contents@end=-1`
  Т.е. визуальный пол hull0 на спавне — **z=0, а не 64** (origin
  спавна z=64 висит на 64u над плоскостью пола; поправка к заданию,
  проверено живым трейсом).

Проверка: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064bsp cargo test` —
**GREEN, 27 unit + 1 integration passed / 0 failed** (+0 doc).

Осталось интегратору: подставить `BspTraceHook` в живой `EngineHooks`
при загруженной карте (сейчас поведение по умолчанию не тронуто);
brush-сабмодели/студии и area-tree клип — прежний периметр.

## TRACETEXTURE+CLIP

Baseline до: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064tt cargo test` —
**GREEN, 27 unit + 1 integration passed / 0 failed**. B069 baseline: **25+1 GREEN**.

(Texture-часть — только в B069: там `SpawnState`/`BspWorldHulls`
с `tex_surfaces`; здесь хука текстур нет, и добавлять не стали.)

### Реализовано

**2. TraceModel/TraceMonsterHull — entity-clip со свипом.**
`Server::trace_model(hooks, from, to, hull, ent_index, world)` и
`trace_monster_hull(hooks, from, to, ent_index, skip, world)`:
композит над существующим `trace_move_local` — новый
`trace_move_local_box` с float-свипом и фильтром «только эта сущность»
(Minkowski: центр пути в `[absmin-maxs, absmax-mins]`; пустой свип =
прежний point-режим со скипом sized-passer/zero-size). Скипы C
(`SV_ClipToLinks`): world, free/invalid, SOLID_NOT/TRIGGER,
ignore, owner-пары. Цель TraceModel больше не является ignore
(фикс: проходил `ent_index` и как ignore, и как only → никогда не
клипился). Ближайший хит выигрывает; **tie → world (хук-хит)**, как
`combine_trace`. World-половины: `Server::hook_trace_hull` /
`hook_trace_box` — для `BspTraceHook` настоящие hull/box трейсы,
иначе нейтральный `trace_move`. У `BspTraceHook` добавлены hull1
(`world_hull1` из `from_brush_model`, GI-бокс игрока) и методы
`trace_hull(k)`/`trace_box(mins,maxs)` (hull2/hull3 отдельно не
трейсятся — как и раньше, остальное → hull0-точка).

**3. fInWater.**
`TraceRes.inwater: bool` (аддитивно; все конструкторы обновлены,
дефолт нейтрального трейта — `false`). `BspTraceHook` ставит флаг по
концу трейса: `is_water_contents(point_contents(endpos))`
(WATER=-3/SLIME=-4/LAVA=-5; константы CONTENTS_* добавлены).
Entity-хит в `combine_trace_box` обогащается через
`EngineHooks::point_contents` (новый хук-метод, дефолт EMPTY;
у `BspTraceHook` — настоящий hull0 contents). Стек-переполнение
рекурсии `point_contents` при внедрении найдено тестом cross_ent
и исправлено (прямой вызов world).

### Тесты (новые, 2 unit; прежних 27 сохранены)

- `bsp_hook_trace_model_monster_hull_entity_nearer_than_wall` —
  ent2 AABB [50..60]: TraceModel бьёт ent2 (endpos x≈50) раньше
  свободного конца; TraceMonsterHull тоже; мимо — промах; tie с
  world-полом (z=0 точно) держит world (`ent=Some(0)`).
- `bsp_hook_inwater_from_end_contents` — hull0 front=WATER(-3):
  конец в воде → `inwater=true` при `ent=None`; старт в solid → false.

Проверка: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064tt cargo test` —
**GREEN, 31 unit + 1 integration (bsp_cross_ent) passed / 0 failed**
(+0 doc; в прогоне также конкурентный `tests/delta_lst_live.rs` из
параллельного прохода — зелёный, не мой).

### Осталось (интегратору)

- Точный hull-клип по brush-сабмоделям/студиям вместо AABB
  (TraceModel only-сущность клипится по absmin/absmax); area-tree
  вместо `trace_ents()`-перебора.
- hull2/hull3 отдельно не трейсятся (см. выше).
- Texture здесь нет (B069) — если нужен `SV_TraceTexture` на стороне
  cross-ent, звать `BspWorldHulls::trace_texture_name` (B069).

## DELTA.LST

Baseline до правок: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064lst cargo test` —
**GREEN, 27 unit + 1 integration passed / 0 failed** (+0 doc).

### Разобранный формат (net_encode.c: Delta_InitFields/ParseTable/ParseField,
токенизатор COM_ParseFile из common.c; сверено с реальным
`/home/heratxd/Games/cs16/cstrike/delta.lst`, только чтение)

Секция на структуру (порядок секций любой, 8 структур `dt_info`):
`<struct> <none|gamedll|clientdll> [encodeFunc] { ... }`; для `none`
func = `"null"`. Внутри — `DEFINE_DELTA( name, FLAGS, bits, multiplier )`
и `DEFINE_DELTA_POST( name, FLAGS, bits, multiplier, post_multiplier )`,
FLAGS — `DT_*`-токены через `|` до запятой (неизвестные токены C молча
игнорирует). Запятая после `)` опциональна (C подглядывает токен и
откатывает, если не `,`). Токенизатор: пропуск пробелов/`//`-комментариев
до конца строки, `"`-строки, одиночные `{ } ( ) ' ,`, слова до пробела/
разделителя. Имя поля валидируется по статическому `*_fields[]` структуры
(регистр важен, `Q_strcmp`), имя структуры — без регистра (`Q_stricmp`).
После всех секций C безусловно делает `Delta_AddField(event_t,
velocity[0..2], DT_FLOAT|DT_SIGNED, 16, 8.0, 1.0)` (пропуск существующих).
Повторная секция той же структуры в C сбрасывает `numFields` — у нас
заменяет предыдущую. Отступление от C (осознанное): `|` — ещё и
разделитель токенов, поэтому `DT_SIGNED|DT_FLOAT` без пробелов даёт те же
флаги (в C это одно неизвестное слово → flags=0). Числа — префиксные
`Q_atoi`/`Q_atof`; мусор без цифр в Rust = `Err` (в C молча 0).

Реальный CS-файл: 7 секций (movevars_t нет) — clientdata_t none 47
полей, entity_state_t gamedll Entity_Encode 52, entity_state_player_t
gamedll Player_Encode 48, custom_entity_state_t gamedll Custom_Encode 19
(вкл. `DEFINE_DELTA_POST scale/animtime ..., 0.1`), usercmd_t none 15
(без weaponselect; порядок viewangles[1] перед [0]), weapon_data_t none
18, event_t none 14 + 3 авто-velocity = 17.

### Реализовано (только `batches/W2-B064/`, фасад не тронут)

- `pub fn parse_delta_lst(text:&str)->Result<Vec<DeltaTableDef>,String>` —
  `DeltaFieldDef{name,flags,bits,multiplier,post_multiplier}` +
  `DeltaTableDef{name,encode_dll,encode_func,custom_encode,fields}`
  (custom: `CUSTOM_NONE=0/SERVER_ENCODE=1/CLIENT_ENCODE=2`); неизвестная
  структура/поле, нет `{`, обрезанное поле → `Err` (C-аналоги
  `Sys_Error`/`Host_Error`); авто-velocity добавляется только если секция
  event_t есть в файле (секция не изобретается).
- Применение поверх builtin: `pub fn delta_fields_with_lst(table, parsed,
  large_coord)` и холдер `DeltaTables{parse,get,fields_for}` — таблица из
  файла (даже пустая) побеждает, иначе `builtin_delta_fields` (для
  movevars_t без секции — точный C-хардкод `Delta_Init`). Конверсия —
  `delta_table_def_to_fields`: name/offset/size резолвятся по builtin-
  носителю (`usercmd_t`/`movevars_t`/`entity_state_*`); для
  `event_t`/`clientdata_t`/`weapon_data_t` (носителя в батче нет) —
  offset/size 0, интегратор мапит на свои структуры.
- Интеграция у оркестратора: хранить `DeltaTables::parse(text)` и в
  `EngineHooks::delta_fields` вернуть `self.lst.fields_for(table, false)`;
  дефолт трейта (builtin) не изменён.

### Тесты

`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b064lst cargo test` —
**GREEN, 29 unit + 1 bsp + 1 delta_lst_live passed / 0 failed** (+0 doc;
остались 2 предсуществующих warning в нетронутом коде: `self.time =
self.time` lib и `unused_mut` в trace-тесте lib-test).

- новые unit (+2): `delta_lst_synthetic_parse_and_roundtrip` (синтетика:
  комментарии, unspaced `|`, пропущенные запятые; parse→override→
  `delta_write_field`/`delta_read_field` roundtrip usercmd целиком и
  entity origin[0]; movevars fallback = builtin, modelindex bits 10 ≠
  builtin 11), `delta_lst_parse_errors` (пустой/комментарий = Ok0,
  unknown struct/field, нет `{`, нет `)`/`,` , EOF → Err).
- новый integration `tests/delta_lst_live.rs` (skip без файла; поиск:
  DELTA_LST → CS16_DIR/cstrike/delta.lst → CS16_DIR/delta.lst → известные
  пути): дословно при `CS16_DIR=/home/heratxd/Games/cs16`:
  `table clientdata_t none null fields=47`,
  `table entity_state_t gamedll Entity_Encode fields=52`,
  `table entity_state_player_t gamedll Player_Encode fields=48`,
  `table custom_entity_state_t gamedll Custom_Encode fields=19`,
  `table usercmd_t none null fields=15`,
  `table weapon_data_t none null fields=18`,
  `table event_t none null fields=17`,
  `live delta.lst ok: 7 tables from "/home/heratxd/Games/cs16/cstrike/delta.lst"`;
  + roundtrip по реальной usercmd-таблице (forwardmove 100.0 при 12 бит).

### Остаток (интегратор)

- Подключить `DeltaTables` в живой `EngineHooks::delta_fields` (дефолт
  трейта по-прежнему builtin) и `customEncode=gamedll`-колбэки
  (`Delta_AddEncoder`: Entity_Encode/Player_Encode/Custom_Encode) —
  здесь по-прежнему не вызываются (все поля активны).
- Носители `event_t`/`clientdata_t`/`weapon_data_t` в батче отсутствуют:
  их parsed-поля идут с offset/size 0 до мапинга на реальные структуры.
- Расхождения с C: `|`-разделитель (см. выше); авто-velocity без секции
  event_t в файле не создаётся (C создал бы поля на неинициализированной
  таблице); дубли полей внутри секции не проверяются (как в C).
