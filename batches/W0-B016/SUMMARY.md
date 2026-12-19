# W0-B016 — net_buffer.c/.h → Rust

Crate: `w0_b016`, edition 2021, zero deps. `src/lib.rs` — порт, тесты внутри (`#[cfg(test)]`).
`cargo test`: **18 passed, 0 failed** (0 doc-tests). No `unsafe`: C `pData` стал `&mut [u8]`,
dword load/store — через `from_le_bytes`/`to_le_bytes` с паддингом финального неполного dword.

## API (имена — C-имена из net_buffer.h)

Struct: `Sizebuf<'a>` (alias `sizebuf_t`) — поля `b_overflow`, `p_debug_name: Option<&str>`,
`p_data: &'a mut [u8]`, `i_cur_bit: i32`, `n_data_bits: i32`, `features: u32`.
Конструкторы: `Sizebuf::new(data, name)`, `Sizebuf::init_ext(data, name, n_bytes, n_max_bits)`.

Common:
- `BF_InitExt`, `BF_StartWriting` (+ alias `BF_StartReading`), `BF_Clear`, `BF_CheckOverflow`,
  `BF_SeekToBit`, `BF_SeekToByte`, `BF_ExciseBits`, `BF_BigShort`, `BF_InitMasks` (no-op: таблицы `BIT_WRITE_MASKS`/`EXTRA_MASKS` — compile-time const, тот же алгоритм заполнения, что в C)
- Геттеры: `BF_GetNumBytesWritten/Read`, `BF_GetRealBytesWritten/Read`, `BF_GetNumBitsWritten/Read`,
  `BF_GetMaxBits`, `BF_GetMaxBytes`, `BF_GetNumBitsLeft`, `BF_GetNumBytesLeft`, `BF_GetData`
- Утилиты: `PAD_NUMBER`, `BitByte`, `BIT`, `LittleLong`, `LittleFloat`

Bit-write: `BF_WriteOneBit`, `BF_WriteUBitLongExt`, `BF_WriteUBitLong` (макрос C),
`BF_WriteSBitLong`, `BF_WriteBitLong`, `BF_WriteBits`, `BF_WriteBitAngle`, `BF_WriteBitFloat`

Byte-write: `BF_WriteChar/Byte/Short/Word/Long`, `BF_WriteCoord`, `BF_WriteVec3Coord`,
`BF_WriteFloat`, `BF_WriteBytes`, `BF_WriteString(Option<&str>)`

Bit-read: `BF_ReadOneBit`, `BF_ReadUBitLong`, `BF_ReadBitFloat`, `BF_ReadBits`,
`BF_ReadBitAngle`, `BF_ReadSBitLong`, `BF_ReadBitLong`

Byte-read: `BF_ReadChar/Byte/Short/Word/Long`, `BF_ReadAngle` (макрос C), `BF_ReadCoord`,
`BF_ReadVec3Coord(&mut vec3_t)`, `BF_ReadFloat`, `BF_ReadBytes`,
`BF_ReadStringExt -> String`, `BF_ReadStringExtBytes -> Vec<u8>` (raw форма), `BF_ReadString`, `BF_ReadStringLine`

Типы/константы под C-именами (локально, **integrator: dedup** с common.h):
`byte, word, dword, uint, qboolean, vec3_t, MAX_SYSPATH=4096, ENGINE_WRITE_LARGE_COORD=1<<0`.

## Семантика (как в C)

- Биты LSB-first в потоке, dword — little-endian; `SBitLong`: младшие `n-1` бит, sign-bit последним
  (бит-совместимо с сырыми целыми в буфере, как в комментарии C). `i32::MIN` через S32 roundtrip'ится.
- Overflow-write (`WriteUBitLongExt`): `bOverflow=true`, `iCurBit = nDataBits`; `WriteOneBit` на overflow курсор не двигает.
- Overflow-read (`ReadUBitLong`/`SBitLong`): возвращает 0, `bOverflow=true`, курсор = конец.
  Quirk C сохранён: `ReadByte` при `0 <= bits_left < 8` возвращает 0 **без** overflow и без сдвига курсора.
- `BF_Overflow` sticky: флаг не сбрасывается сам, только `BF_Clear`/`BF_StartWriting`.
- `WriteString`: пишет и завершающий NUL (стоп после первого NUL); `None` → один NUL.
- `ReadStringExt`: `%` → `.`, line-режим стопается на `\n`, обрезка на `MAX_SYSPATH-1`.
- Wire-совместимость проверена тестом `wire_bytes_match_c_layout` (ожидаемые байты посчитаны
  независимым референсом от C-раскладки, включая unaligned+dword-spanning запись).

## Отклонения от буквального C (только места, где C — UB/битый)

1. **`BF_ReadBitFloat`** — семантическая версия, а не буквальная сборка байтов из C. Буквальная
   сборка (`pData[byte+3]>>bit | ...`, `LittleLongSW` — no-op на LE) даёт байт-свапнутый паттерн:
   C-пара `WriteBitFloat→ReadBitFloat` не roundtrip'ится (в дереве вызовов нет). Порт читает те же
   32 бита, что пишет `WriteBitFloat`, и возвращает исходный float. Если нужен бит-в-бит баг C — одна строка.
2. `BF_ReadStringExt` возвращает owned `String` вместо `static char*`; байты >127 — lossy UTF-8,
   для raw-байтов есть `BF_ReadStringExtBytes`.
3. Guards вместо UB: `numbits ∉ 0..=32`, отрицательные позиции/невалидные длины → overflow/0;
   `nBits`/`nBytes` клампятся к длине слайса; финальный неполный dword паддится нулями вместо
   чтения за пределами буфера. Для валидных вызовов поведение идентично C.
4. `BF_WriteVec3Coord` принимает `&[f32]` (guard при len<3); `BF_BigShort`/`LittleLong`/`LittleFloat` —
   cfg по `target_endian`, как `#ifdef XASH_BIG_ENDIAN` в C.

## Stubs

Нет. Функций, требующих network/engine state, в паре нет; единственная внешняя зависимость —
`host.features & ENGINE_WRITE_LARGE_COORD` в coord read/write — заменена полем `Sizebuf.features`
(см. NEEDS), `todo!()` не понадобился.

## NEEDS (integrator)

- **integrator: dedup** — `byte/word/dword/uint/qboolean/vec3_t/MAX_SYSPATH/BIT/PAD_NUMBER/LittleLong/LittleFloat/BigShort` против настоящего common.h порта; оставить один источник.
- **integrator: dedup** — `Sizebuf.features`: при инициализации буфера прокидывать `host.features`
  (сейчас поле = 0, coord = стандартное деление на 8; с флагом `ENGINE_WRITE_LARGE_COORD` — на 2).
- Подтвердить решение по `BF_ReadBitFloat` (отклонение №1 выше), если где-то всплывёт внешний пир с C-реализацией.
- При интеграции в движок: буфер больше не обязан быть dword-aligned/кратным 4 (C требовал assert) — можно оставить как есть.

## Тесты (18)

Roundtrips: Byte/Char/Short/Word/Long (вкл. MIN/MAX/отрицательные), UBitLong unaligned+spanning+SBitLong,
Float+BitFloat (по битам, вкл. -0.0), String (+`%`→`.`), StringLine, Bytes+partial bits (3/12 бит),
Coord default+large, Vec3Coord, BitAngle+ReadAngle.
Overflow: write (флаг+кламп курсора, `WriteString→false`, `BF_Clear`+переиспользование),
read (0 + флаг + курсор в конце), quirk `ReadByte` при <8 бит остатка.
Прочее: маски/`BitByte`, `BF_BigShort`, счётчики/seek, `BF_ExciseBits`, `BF_InitExt`/`BF_StartWriting`
лимиты, буфер не кратный 4 байтам, wire-bytes vs независимый референс.
## DEDUP wave1C

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (3) — заменены одним `pub use xtypes::{byte, uint, word};`

- `byte` — `u8`, идентичен канону.
- `word` — `u16`, идентичен канону.
- `uint` — `u32`, идентичен канону.

### Kept (2) + reason

- `qboolean = bool` — KEPT: canon `qboolean` — `#[repr(C)] enum`; локальные сигнатуры/тела завязаны на `bool`: `BF_WriteBitLong(.., b_signed: qboolean)` с `if b_signed`, `BF_ReadStringExtBytes(.., b_line: qboolean)`, возвраты `false`, тесты `assert!(BF_WriteString(...))`.
- `vec3_t = [f32; 3]` — KEPT: canon `vec3_t = Vec3{x,y,z}` (struct) против локального массива; `BF_ReadVec3Coord(bf, fa: &mut vec3_t)` пишет `fa[0]/fa[1]/fa[2]`, тест передаёт `&mut [0.0f32; 3]` и сравнивает с `[1.0, -2.0, 3.25]` — array-indexed/array-literal usage.

Примечание: `dword = u32` оставлен локально — имени `dword` в каноне нет (`uint`/`uint32_t` — другие имена, exact-name dedup неприменим).

### Counts (verbatim)

- Replaced: 3 (`byte`, `uint`, `word`)
- Kept: 2 (`qboolean`, `vec3_t`) + `dword` (нет в каноне)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B016`) — `18 passed; 0 failed; 0 ignored` (unit), `0 passed; 0 failed` (doc-tests). Совпадает с исходными 18/0.
- Очищено: локальные `target/` и `Cargo.lock` удалены.
