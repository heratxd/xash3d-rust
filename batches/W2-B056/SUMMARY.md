# W2-B056 — network.c → Rust (PASS 1 + FIX PASS)

Источник: `engine/common/network.c` (Xash3D). Crate: `batches/W2-B056/` (`w2_b056`, edition 2021, zero deps, `src/lib.rs`, 3486 строк).

## FIX PASS (BATCH_TEST_REPORT2.md, `## W2-B056`)

Обе ошибки из лога исправлены в `src/lib.rs`, семантика сохранена:

1. **E0308 `match` arms have incompatible types** (`string_to_sockaddr_inner`, ~стр. 630–645): ветка `None` у `cache` раньше возвращала `[u8; 4]` от `resolver.resolve_ipv4()` при типе ветки `Some(c) = &mut NsResolveCache`. Теперь `None`-ветка расходится через `return` (тип arms — `!`): синхронный fallback как в C (`asyncfailed` → `pGetHostByName`): `Some(v) if v != [0;4]` → `*adr = NetAdr::ip(v, port_host)`, `SockaddrResult::Ok`; иначе `SockaddrResult::Failed`. Условие `v != [0;4]` эквивалентно последующему C-правилу `if (!ip) return 0`.
2. **E0369 cannot add `&str` to `&str`** (тест `http_add_download_ids_and_list`, стр. 3367): `"http://example.test:80//dl" + "a.bsp"` → `&("http://example.test:80//dl".to_owned() + "a.bsp")`. Только тест, рантайм-код не затронут.

При входе в этот FIX PASS обе правки уже присутствовали в файле; код дополнительно не переписывался — выполнена проверка и закрыта документация (эта SUMMARY).

## Что портировано (PASS 1, trait-driven)

- **Адреса**: `NetAdr`/`NetAdrType`/`NetSrc` (порт хранится в network byte order, как C `sin_port`), формат/разбор IP/loopback/IPX-строк, `net_compare_adr`/`net_compare_base_adr` с сохранёнными квирками C (NA_BROADCAST/NA_UNUSED → false), классический inet_aton (1–4 части, dec/oct/hex), `parse_ipx_string`, `split_host_port` (порт — atoi после последнего ':').
- **Резолв**: `trait HostResolver` + std-адаптер на `ToSocketAddrs`; `NsResolveCache` — симуляция async-потока C (`busy`/`hostname`/`result`, `complete()`/`complete_failed()`, `spawn_fails` → sync fallback); `net_string_to_adr[_nb]` (коды 1/0/2, localhost/loopback особая ветка).
- **Loopback**: кольца `Loopback`/`LoopbackPair` (MAX_LOOPBACK=4, переполнение как в C), пара клиент↔сервер.
- **Сокеты**: `trait UdpSocket`/`UdpFactory` + `StdUdpSocketAdapter` (nonblocking + broadcast, как NET_IPSocket) и скриптовые моки; `NetSystem` — Init/Shutdown/Config/OpenIP/GetLocalAddress/SendPacket/GetPacket с маршрутизацией по типу адреса (loopback/IP/IPX-стаб/bad type).
- **Fakelag/fakeloss**: `LagSimulator` (`adjust_lag` с forced-zero без dev-режима, `lag_packet`: очередь + отрицательный fakeloss «каждый n-й», положительный — по `random_long`).
- **Ошибки**: `NetError` (маппинг io::ErrorKind) и таблица `wsa_error_string` целиком, включая опечатку оригинала `WSWSAECONNABORTEDAEINTR` для 10053.
- **HTTP/fastdl**: `HttpDownloader` + трейты `TcpLike`/`TcpFactory` (std-адаптеры и моки), `HttpFs` (sink/rename/remove), `HttpFx` (Msg, Cbuf_AddText, cvar'ы, CL_ProcessFile, frametime); парсинг URL/заголовков, список download'ов, custom servers, переход на следующий сервер при ошибке, отмена/skip.

## NEEDS / отклонения

- **DEDUP(cross-batch)**: `NetAdr`/`NetSrc`, `NET_MAX_PAYLOAD`, уровни MsgDev, `pretifymem` — помечены `// DEDUP:` в коде; при интеграции слить с центральными портами (netadr.h, netchan.h, common.h/common.c).
- **За оркестратором**: `EngineNet` (cvar'ы, host.realtime, Msg/Host_Error), `HttpFx`/`HttpFs` — контракты трейтами, реализаций движка здесь нет.
- **IPX**: стаб как сборка без `XASH_IPX` — сокетов нет (`to_socket_addr` → None), строки IPX парсятся/форматируются.
- **Async resolve**: реального потока нет, завершение симулируется `NsResolveCache::complete()`; `detach_thread` — no-op.
- **TCP std-адаптер**: `TcpStream::connect` блокирующий — `ConnectError::InProgress` из него не получить (нужен неблокирующий connect при интеграции).
- **Битая hex-пара IPX**: в C `sscanf` оставляет значение неинициализированным; здесь документированно 0.
- Предупреждения сборки: 2 dead_code в тестовых хелперах (`set_cvar_int`, поле `MemFs::last_sink`) — не ошибки.

## API (подсчитано по `src/lib.rs`)

- pub fn (свободные + методы): **100**
- pub типов: **37** (19 struct, 9 enum, 8 trait, 1 type alias `LagQueue`)
- pub const: **17** (16 верхнего уровня + `NetSrc::COUNT`)
- `todo!()` / `unimplemented!()`: **0**
- Трейты: `HostResolver`, `UdpSocket`, `UdpFactory`, `EngineNet`, `TcpLike`, `TcpFactory`, `HttpFs`, `HttpFx`

## Тесты

`CARGO_TARGET_DIR=/tmp/opencode/t-w2b056 cargo test` — **GREEN**:

```
running 27 tests
test result: ok. 27 passed; 0 failed; 0 ignored
Doc-tests: 0 passed; 0 failed
```

Покрытие: адреса/сравнение (включая broadcast-квirk), inet_addr формы, IPX roundtrip, async-resolve state machine, numeric-named resolve и порты, loopback ring/cross/overflow, маршруты send/get (моки, oversize skip), fakelag convergence/forced-zero, fakeloss negative interval, delay-доставка, config (early-return, open sockets, dedicated error), get_local_address, std UDP loopback roundtrip, WSA-таблица, HTTP (URL/headers/request, custom servers, add/list, full download, error→next server, no servers/cancel, connect in-progress wait).
