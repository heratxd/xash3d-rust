# W1-B048 — protocol.h → Rust

Портирован один файл: `xash3d/engine/common/protocol.h` (153 строки) → standalone crate `w1_b048` (edition 2021, ноль зависимостей, только `batches/W1-B048/`).

## API count: 113 публичных элементов

- 103 top-level `pub const`: `CS_SIZE`(dedup-алиас, см. ниже) + `PROTOCOL_VERSION=48` + 53× `svc_*` + 11× `clc_*` + лимиты (`MAX_VISIBLE_PACKET`, `MAX_CLIENT*`, `MAX_WEAPON*`, `MAX_EVENT*`, `MAX_MODEL*`, `MAX_SOUND*`, `MAX_ENTITY*`/`MAX_EDICTS`, `MAX_CUSTOM`, `MAX_USER_MESSAGES`, `MAX_DLIGHTS`, `MAX_ELIGHTS`, `MAX_LIGHTSTYLES`, `MAX_RENDER_DECALS`, `NUM_BACKUP_COMMAND_BITS`/`MAX_BACKUP_COMMANDS`, `MAX_RESOURCES=6144`) + 9× `SND_*` + 6× `FDECAL_*`.
- 4 типа: `SvcMessage` (enum, 53 варианта), `ClcMessage` (enum, 11 вариантов), `ResourceList` (struct `resourcelist_t`: `rescount: i32`, `restype: [i32; 6144]`, `resnames: [[u8; 64]; 6144]`), алиас `resourcelist_t = ResourceList`.
- 6 associated items: у обоих enum — `ALL`, `id()`, `from_id()`.

## Точность значений

- Все `svc_*`/`clc_*` id exactly как в оригинале, включая дыры `svc_*`: 46, 49, 50, 53..=56 не присвоены (`from_id` → `None`); первый `svc_bad=0`, последний `svc_lastmsg=64`; первый `clc_bad=0`, последний `clc_requestcvarvalue2=10`.
- Флаги: `SND_*` биты 0..=8 (1..256); `FDECAL_*` 0x01/0x02/0x04/0x20/0x40/0x80. Биты 0x08/0x10 в оригинале — только комментарии `reserved`, констант нет (намеренно не заведены).

## Dep aliases (local, dedup)

- `CS_SIZE = 64` — локальный алиас из `engine/common/common.h:198` (`#define CS_SIZE 64`), нужен только для `ResourceList.resnames`. Помечен `dedup` в doc-комментарии; внешней зависимости нет.

## NEEDS

none (кроме локального dedup-алиаса `CS_SIZE` выше).

## Проверка

`cargo test` — green, 7/7 integration-тестов (`tests/protocol.rs`): версия протокола, первые/последние `svc`/`clc` + дыры и roundtrip `from_id`, все лимиты, `SND_*`/`FDECAL_*`, форма/размер `ResourceList`.
