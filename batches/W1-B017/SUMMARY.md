# W1-B017 — hltv.h

Источник: `xash3d/common/hltv.h` (64 строки, только `#define`-константы, без типов/функций/структур).

## API (src/lib.rs, `i32`, значения 1:1)

Всего 35 констант:

- Типы клиента HLTV (4): `TYPE_CLIENT=0`, `TYPE_PROXY=1`, `TYPE_COMMENTATOR=3`, `TYPE_DEMO=4` (значение `2` в C отсутствует — сохранено)
- Подкоманды `svc_hltv` (3): `HLTV_ACTIVE=0`, `HLTV_STATUS=1`, `HLTV_LISTEN=2`
- Подкоманды `svc_director` (17): `DRC_CMD_NONE=0` … `DRC_CMD_WAYPOINTS=15` (16 шт. подряд) + `DRC_CMD_LAST=15` (= `DRC_CMD_WAYPOINTS`)
- Флаги события HLTV_EVENT (8): `DRC_FLAG_PRIO_MASK=0x0F`, `DRC_FLAG_SIDE=(1<<4)`, `DRC_FLAG_DRAMATIC=(1<<5)`, `DRC_FLAG_SLOWMOTION=(1<<6)`, `DRC_FLAG_FACEPLAYER=(1<<7)`, `DRC_FLAG_INTRO=(1<<8)`, `DRC_FLAG_FINAL=(1<<9)`, `DRC_FLAG_NO_RANDOM=(1<<10)`
- Флаги `DRC_CMD_WAYPOINT` (3): `DRC_FLAG_STARTPATH=1`, `DRC_FLAG_SLOWSTART=2`, `DRC_FLAG_SLOWEND=4`

Крейт: `w1_b017`, edition 2021, zero deps. Комментарии из заголовка сохранены у констант. Тип `i32` — по C `int`-литералам/сдвигам.

## Зависимости / dedup
Нет. Внешних типов, структур и указателей на функции в оригинале нет; локальных алиасов не добавлялось.

## NEEDS
none

Проверка: `cargo test` — 5 passed.
