# W2-B064 — `xash3d/engine/server/sv_client.c` (3699 строк) → Rust (crate `w2_b064`)

PASS 2 (FIX): `cargo test` GREEN — **18 passed, 0 failed, 0 ignored** (0 doc-тестов).
Трогалась только `batches/W2-B064/`. Crate: `Cargo.toml` (package `w2_b064`, edition 2021,
**0 зависимостей**), `src/lib.rs` (~3600 строк, `#![forbid(unsafe_code)]`), тесты — unit в `src/lib.rs`.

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
