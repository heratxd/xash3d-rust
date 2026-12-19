# W2-B067 — `engine/server/sv_filter.c` (456 строк) → Rust

Crate: `batches/W2-B067/` (`w2_b067`, edition 2021, zero deps, `src/lib.rs`).
PASS 2 (FIX): cargo test GREEN — 17 passed, 0 failed (2 warnings unused_assignments, логика не тронута).

## Реализовано (REAL)

- **`ServerFilter`** — оба глобальных списка C (`ipfilter`/`cidfilter`)
  в виде `Vec`, индекс 0 = голова; вставка в голову, удаление первой
  точной записи. Внутренний `seq` у каждой записи повторяет
  pointer-семантику обходов при purge.
- **IP-логика (семантика адреса — бит-в-бит)**:
  - запаковка `ip[0]<<24|ip[1]<<16|ip[2]<<8|ip[3]`
    (`NetAddr::pack_ip` / `ip_bytes_to_u32`, макрос `IPARGS` → `ip_args`);
  - матч `(ip & mask) == (filter.ip & mask)`;
  - `string_to_ip` — точный порт `StringToIP`: первый символ должен быть
    цифрой, окч — `u8` с wrap (256→0), неразобранные окч = 0, их маска = 0,
    маска применяется через `&` по окчетам, нецифровая маска игнорируется.
- **`check_id` / `check_ip_packed`** — purge просроченных (`endTime != 0 &&
  realtime > endTime`) в ходе проверки, с сохранением quirks C:
  stale-`len` в `SV_CheckID` (считается до purge, `Q_strncmp` читает NUL
  за концом короткой строки), purge хвоста → немедленный `false`,
  пустой id матчится при непустом списке.
- **Команды**: `ban_id` (срез `STEAM_`/`VALVE_`/`XASH_`, разрешение
  `#userid` и по префиксу `Info_ValueForKey(useragent,"i")`, `kick` →
  текст команды), `add_ip`, `remove_ip_cmd`, `remove_id_cmd` (слот `#n`).
  Дедлайн: `minutes != 0 → realtime + minutes*60`, иначе permanent (0).
- **list/write**: строки `list_id`/`list_ip`/`write_*_content` совпадают
  с C-форматами (включая опечатку `expries` и `%f` → `{:.6}`), просроченные
  в list просто пропускаются, в write попадают только permanent.
  `add_id_entry` обрезает id до 255 байт (`string[256]` в C).
  `shutdown_filter` очищает оба списка; таблица команд — `FILTER_COMMANDS`.

## Stub / внешнее (инжектится параметрами)

- `host.realtime` → параметр `realtime: f32`.
- `Cmd_Argv`/`Cmd_AddCommand`/`Msg`/`MsgDev`/`Cbuf_AddText` → параметры
  и возвращаемые `String`/исходы (`BanIdOutcome` и др.).
- `FS_Open`/`FS_Printf`/`FS_Close`, cvar `bannedcfgfile`/`listipcfgfile`,
  `Q_timestamp` → `write_*_content(filename, year) -> String`.
- `svs.clients`/`SV_ClientById` (`state`/`userid`)/`sv_maxclients` →
  срез `BanClient { userid, useragent, active }` (`remove_id_cmd`:
  длина среза = maxclients).
- `ipfilter_t.time` всегда 0.0, как в C (поле нигде не выставляется).

## DEDUP (локальные минимумы, заменить общими при интеграции)

- `NetAddr`/`NetAddrType` ← `common/netadr.h` (`netadr_t`, нужны `ip[4]`).
- `q_atof`/`q_atoi` ← crtlib (`Q_atof`/`Q_atoi`).
- `info_value_for_key` ← `engine/common/infostring.c`.

## NEEDS (интеграция у оркестратора)

1. Подключить команды к Cmd-системе движка по `FILTER_COMMANDS`,
   `realtime` брать из `host.realtime`.
2. Писать `write_*_content(...)` в файлы из cvar'ов; год — `Q_timestamp`.
3. Передавать реальный массив клиентов как `&[BanClient]`.
4. Заменить DEDUP-типы на общие типы крейта движка (netadr, crtlib,
   infostring), сохранив сигнатуры.
5. Решить, нужны ли quirks `check_id` (stale-len, purge-хвоста) в живом
   коде — сейчас сохранены как в оригинале; при >255-байт id `add_id_entry`
   удаляет по обрезанному значению (в C RemoveID идёт по необрезанному).

## Тесты (в `src/lib.rs`)

17 тестов: StringToIP (partial/mask/wrap/reject), add/dedup/remove IP,
check_ip mask+purge, check_id prefix/stale-len/purge, ban_id (strip,
#userid, kick, NotImplemented, BadId), removeid по слотам, list/write
форматы, shutdown, хелперы.

## FIX PASS (W2-B067, E0308 из BATCH_TEST_REPORT2.md)

- `src/lib.rs:1062`: `useragent: "\\i\\999\\name\\ghost"` (&str) →
  `.to_string()` (поле `String`, как у соседних записей в `clients()`).
  Единственная ошибка компиляции в логе.
- Заодно всплывший после фикса компиляции падший тест
  `string_to_ip_rejects_and_wraps`: ожидание маски для
  `"10.0.0.0"` с нецифровой/пустой маской было `255.255.0.0`, по C
  (`xash3d/engine/server/sv_filter.c:305,313-314`) — после разбора
  каждого из 4 октетов `mask[i]=255`, нецифровая маска → `goto end`,
  итого `255.255.255.255`. Имплементация соответствовала C, поправлено
  только ожидание в тесте.
- Итог: `cargo test` GREEN, 17 passed / 0 failed / 0 ignored.
