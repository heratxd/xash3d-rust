# W2-B051 — masterlist.c → Rust (PASS 1)

Источник: `xash3d/engine/common/masterlist.c` (255 строк).
Крейт: `batches/W2-B051/`, `w2_b051`, edition 2021, zero deps, один `src/lib.rs` (853 строки).

## Сделано (реальное, не стабы)

Ядро masterlist.c один-к-одному:

- `MasterList` / `Master` — список мастеров (Vec вместо связного, порядок = append в хвост), `modified`.
- `add_master(addr, save)` — включая quirk оригинала: dedup-цикл C не проверяет хвостовой узел, дубль хвоста (и единственного элемента) добавляется повторно. Адрес режется до 255 байт (`Q_strncpy(..., MAX_STRING=256)`).
- `add_master_cmd(argv)` — `NET_AddMaster_f`: ровно 2 argv, иначе usage; `save=true`, `modified=true` даже при дубле.
- `clear_masters()` — `modified` не трогает, как в C.
- `list_masters()` — точный текст: `Master servers\n=============\n` + `%d\t%s\n`.
- `send_to_masters[_report]()` — `NET_SendToMasters`: skip `sent`; resolve fail (0) → пометка sent + адрес в `failed` (лог `Can't resolve adr` в C); resolve pending (2) → `wait=true`, не шлёт; OK (1) → sent + отправка. Сброс всех `sent` только если `!wait`. Возврат = wait ("would block").
- `load_masters(Option<&[u8]>)` / `load_masters_from_path` — токены `master <addr>` из `xashcomm.lst`; нет файла → no-op, `modified` не тронут; есть → в конце `modified=false`. Quirk: висячий `master` на EOF добавляет пустой адрес (C берёт пустой токен COM_ParseFile).
- `save_masters()` / `save_masters_to_path()` — только `save=true`, формат `master %s\n`; при `!modified` ничего не пишет. Quirk: `modified` после сохранения не сбрасывается, как в C.
- `init_masters(file)` — дефолты `ms.xash.su:27010`, `ms2.xash.su:27010` (save=false) + загрузка. `COMMAND_SPECS` — 3 команды с restricted-флагами и описаниями из C.
- `next_token()` — порт `COM_ParseFile` (common.c): пробелы, `//`-комментарии, quoted с `\"`, single-char `{ } ( ) ' ,`.

Сокеты: трейт `DatagramSocket` (`resolve_nb` / `send_datagram` / `recv_datagram`) + минимальные `NetAdr`, `ResolveNb` — помечены `dedup` (заменить общими типами движка при объединении). `recv` в masterlist.c не нужен (ответы — netchan-слой), но входит в трейт.

Wire-пакеты вызывающих (в masterlist.c только проброс байтов; форматы — у вызывающих, помечены источниками в коде):

- `HEARTBEAT_PACKET = [b'q', 0xFF]` — `Master_Add` (sv_main.c:715).
- `SHUTDOWN_PACKET = [0x62, 0x0A]` — `Master_Shutdown` (sv_main.c:755).
- `build_scan_request(nat, gamedir, clver)` — `CL_InternetServers_f` (cl_main.c:1227): префикс `1\xFF0.0.0.0:0\x00` + infostring `\nat\<v>\gamedir\<v>\clver\<v>` с гардами `Info_SetValueForKey` (infostring.c) + завершающий NUL (длина отправки в C включает его).
- `parse_serverlist_entries()` / `parse_serverlist_reply()` — ответ `f` (cl_main.c:1807): `\xFF\xFF\xFF\xFF` + `f\n` + записи 6 байт (4 IP + порт; wire-порядок порта — BE: BF_ReadShort LE-битстрим × BE-поле `netadr_t.port` сокращаются, проверено по `pNtohs` в NET_AdrToString); запись с портом 0 — терминатор, неполный хвост игнорируется.

## Стабы / не сделано

- Регистрация команд в Cmd-системе движка (`Cmd_AddRestrictedCommand`/`Cmd_AddCommand`) — только `COMMAND_SPECS`; нужен Cmd-трейт движка.
- `Msg`/`MsgDev` — заменены возвращаемыми значениями (`list_masters` → String, `SendReport.failed`, `SaveOutcome`); печать на вызывающем.
- Реальная UDP-реализация `DatagramSocket` + DNS (`NET_StringToAdrNB`) — вне файла; в тестах мок.
- Вытеснение ключей в `Info_SetValueForKey` при переполнении 499 байт — для фиксированных ключей scan-запроса недостижимо (каждое значение < 64), помечено в коде.
- Ответ сервера мастеру (`SV_AddToMaster`, sv_main.c) — другой файл, не здесь.

## NEEDS (от оркестратора при дедупе)

- Общий `netadr_t` и сетевой трейт взамен локальных `NetAdr`/`DatagramSocket`/`ResolveNb`.
- Cmd-система: `addmaster` (restricted), `clearmasters` (restricted), `listmasters`.
- FS-слой движка вместо `std::fs` в `*_from_path`/`*_to_path` (путь `xashcomm.lst`).

## Тесты (13, в src/lib.rs)

Точные байты scan-запроса/heartbeat/shutdown; гарды infostring; разбор `f`-ответа (терминатор, неполный хвост, плохой токен); dedup-quirk хвоста; обрезка 255; `send_to_masters` wait/pending/fail/повтор; load/save roundtrip и `save=false` дефолты; висячий `master`; формат `list_masters`; токенизатор COM_ParseFile. Cargo не запускался (PASS 1 — центральный тест у оркестратора).

## Fix pass (report3: 11 passed / 2 failed)

Падали `serverlist_entries_parse_and_terminator` и `serverlist_reply_datagram`: `left: 27038, right: 27015`. Код не трогался — исправлен только тест (байты), т.к. тест противоречил C:

- C: `servadr.port = BF_ReadShort(msg)` (cl_main.c:1816) — битстрим, байт-выровнен после строки/`BF_ReadBytes`, даёт LE-значение; поле `netadr_t.port` печатается через `pNtohs` (network.c:685). Двойной своп = host-порт из wire-байт в BE-порядке — ровно то, что делает `parse_serverlist_entries` (`u16::from_be_bytes`). Для wire `69 9E` C отдаёт 27038 (BF_ReadShort=-24983 → word 0x9E69 → pNtohs 0x699E).
- В тесте стояли байты `69 9E` при ожидаемом 27015: ни BE (27038), ни LE (40553) такого не дают. 27015 = 0x6987, т.е. BE-байты `69 87`.
- Фикс: в обоих тестах `0x9E` → `0x87`; ожидаемый порт/строка 27015 не менялись.

Итог: `cargo test` — 13 passed / 0 failed.
