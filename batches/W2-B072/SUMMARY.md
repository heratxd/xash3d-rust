# W2-B072 — sv_main.c -> Rust

Источник: `xash3d/engine/server/sv_main.c` (1128 строк).
Крейт: `batches/W2-B072/` (`w2_b072`, edition 2021, zero deps, `src/lib.rs`, 1594 строк).

## API done (по C)

- Константы/хелперы: `MAX_HEARTBEAT=-99999`, `heartbeat_seconds` (60 NAT / 300),
  `PROTOCOL_VERSION=48`, `PORT_SERVER=27015`, `NETSPLIT_HEADER_SIZE=18`,
  `sv_update_mask`, CVAR_* флаги, `svc_*`, print levels, `FL_*`/`EF_*`.
- Типы (dedup-минимумы): `ClientState`, `NetAdr`, `SvClient`, `EdictStub`,
  `MoveVars`, `Cvar`/`CvarSpec`, `byte`, `qboolean`, `c_atoi`/`c_atof`.
- Трейт движковых зависимостей `SvHost` (все методы — безопасные дефолты):
  calc_ping, physics, send_client_messages, net_send_to_masters,
  connectionless_packet, remote_command, netchan_process/fragments,
  netsplit_get_long, broadcast/drop/pause, write_delta_movevars, transmit_final и др.
- `ServerMain`: SV_Init (114 cvar-спек, порядок/дефолты как в C, динамические
  `protocol`/`port`/`gamedir`/`sv_forcesimulating`), SV_CalcPings,
  SV_HasActivePlayers, SV_CalcPacketLoss, SV_UpdateMovevars (кламп `sv_zmax`
  256 / 32767 / 131070 по ENGINE_WRITE_LARGE_COORD, delta только при written),
  SV_UpdateServerInfo/pfnUpdateServerInfo, SV_CheckCmdTimes, SV_ReadPackets
  (классификация connectionless/netsplit/qport, rcon-only до инициализации,
  port fixup, zombie/fragment-пути), SV_CheckTimeouts, SV_PrepWorldFrame,
  SV_ProcessFile, SV_DownloadResources_f, SV_IsSimulating/SV_RunGameFrame,
  Host_ServerFrame (порядок вызовов), Master_Heartbeat/Add/Shutdown,
  SV_AddToMaster (info-строка «0\n»), SV_ProcessUserAgent, SV_FinalMessage
  (байты), SV_Shutdown.
- Info-string хелперы: `info_value_for_key` (отсутствует => ""), `info_set_value_for_key`.

## NEEDS (dedup у оркестратора)

- Свести `SvHost`, `SvClient`, `MoveVars`, `Cvar`, `NetAdr`, `EdictStub` с
  общими движковыми типами соседних крейтов (sv_client/sv_frame/net_chan и т.д.).
- Реальные тела за трейтом: SV_CalcPing, SV_Physics, Netchan_*, MSG_WriteDeltaMovevars,
  NET_SendToMasters и прочие вызовы по умолчанию — заглушки.

## Fix pass (W2-B072)

- Было: центральный прогон 18 passed / 1 failed (`movevars_clamp_and_delta`:
  `left: 0.0, right: 800.0` на `s.oldmovevars.gravity`).
- Суд по C (`sv_main.c:273-278`): реализация не виновата, чинил тест.
  `SV_UpdateMovevars(initialize=true)` после заполнения movevars делает
  `if( initialize ) return;` — `oldmovevars` не обновляется; в `sv_init.c:339`
  он зануляется (`Q_memset(...oldmovevars, 0...)`), т.е. остаётся 0.0.
  Тест ошибочно ждал 800.0. Копия в oldmovevars происходит только при
  `MSG_WriteDeltaMovevars(...) == true` (sv_main.c:275-276), а
  `physinfo->modified=false` (строка 278) — безусловна.
- Фикс: только тест — ожидание `oldmovevars.gravity == 0.0` после initialize и
  после delta с `written=false`; добавлена ветка `written=true` →
  `oldmovevars.gravity == 111.0` и сброс modified. Прод-код не тронут.
- Стало: `cargo test` — 19 passed / 0 failed.

## Counts

- Файлов: 4 (Cargo.toml, Cargo.lock, src/lib.rs, SUMMARY.md)
- Тестов: 19 (`#[cfg(test)]` в lib.rs)
- Cvar-спек SV_Init: 114
- Зависимостей crate: 0
