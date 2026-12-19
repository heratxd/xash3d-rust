# W3-B211 — miniutl.h → Rust (PASS 1)

Источник: `xash3d/mainui/miniutl/miniutl.h` (208 строк, Flying With Gauss, 2019).
Крейт: `batches/W3-B211/` (`w3_b211`, edition 2021, ZERO deps, `src/lib.rs`).
Трогнут только `batches/W3-B211/`. Тесты не гонялись (PASS 1: файлы, центральный cargo test — оркестратор).

## Что портировано (REAL)

- **Типы (9):** `int8, uint8, int16, uint16, int32, uint32, int64, uint64, uint`
  (`unsigned int` = `u32`; ветка MSVC6 и `<stdint.h>` дают одинаковые ширины — один набор алиасов).
- **Функции (23 с C-алиасами):** `assert_msg`, `error`, `msg`, `pv_alloc`, `pv_realloc`,
  `free_pv`, `secure_zero_memory`, `min`, `max`, `array_size`, `construct`, `copy_construct`,
  `destruct` + C-имена `Error, PvAlloc, PvRealloc, FreePv, SecureZeroMemory, Min, Max,
  Construct, CopyConstruct, Destruct`. При этом `Min`/`Max` возвращают ссылку на
  операнд-победитель (при равенстве — второй, как в C), `error` = `puts` + `abort`.
- **Макросы (14):** `Assert, DbgAssert, AssertMsg, AssertMsg1, DbgAssertMsg1, AssertMsg2,
  AssertEquals, VerifyEquals, Msg, COMPILE_TIME_ASSERT, compile_time_assert,
  MEM_ALLOC_CREDIT_CLASS, V_ARRAYSIZE, v_array_size`.
  `AssertMsg` в debug форматирует сообщение в буфер ≤1023 символа и **выбрасывает его**
  (как C: `buf` после `_vsnprintf` не используется), затем `assert!(pred)`.
  `AssertEquals` в debug оценивает каждый операнд дважды (сравнение + аргумент сообщения,
  порядок «Expected …, but got …!» как в C); в release — только `_exp` (ветка `( x )`).
- **Аллокатор:** `pv_alloc/pv_realloc/free_pv` — extern "C" `malloc/realloc/free`
  (C `realloc/free` не требуют старого размера; `std::alloc` его требует — extern C честнее).
- **NEEDS внутри файла:** нет внешних типов — локальных dedup-типов не понадобилось.

## Module map (чужие miniutl-заголовки не дублируются)

`miniutl.h:82` включает **только** `strtools.h` → задокументирован в шапке `lib.rs`, контент не перенесён:
`V_strlen/V_strcmp/...`, `V_strncmp`, `V_strnicmp`, `V_strnchr`, `V_stristr`, `V_strnistr`,
`V_stricmp`, `V_strncpy`, `V_vsnprintf[_Ret]`, `V_snprintf`, `V_strncat`,
`COPY_ALL_CHARACTERS`, `V_isspace`, сплит-хелперы — отдельный батч.
Цикл C: `strtools.h:21` включает `miniutl.h` обратно (`#pragma once`);
порт `strtools` должен зависеть от этого крейта ради `int8..uint64/uint`.
Заголовки, включающие `miniutl.h` сами (grep-проверено): `strtools.h:21`,
`utlmemory.h:18`, `utlstring.h:13`, `generichash.h:27`, `minbase_endian.h:11`.
Остальные соседи (`bitstring.h`, `fmtstr.h`, `ipv6text.h`, `utlbuffer.h`,
`utlhashmap.h`, `utllinkedlist.h`, `utlmap.h`, `utlpriorityqueue.h`,
`utlrbtree.h`, `utlvector.h` + `.cpp/.c`) этим файлом не инклюдятся — отдельные батчи,
карта включений между ними записана в шапке `lib.rs`.

## NEEDS / отклонения

1. **Формат `%d` → `{}`:** `AssertMsg1/2/AssertEquals/Msg!` принимают Rust-формат `format_args!`;
   C-вызовы с `%d` портёр колсайтов обязан переписать на `{}` (инты `Display`).
2. **SAL и компиляторные макросы отброшены как no-op (документировано 19 шт.):**
   `FORCEINLINE` → `#[inline(always)]`; `FMTFUNCTION` → не нужен (проверка `format_args!` встроена);
   `PRINTF_FORMAT_STRING, SCANF_FORMAT_STRING, IN_Z, IN_CAP, IN_BYTECAP, OUT_Z_CAP, OUT_CAP,
   OUT_BYTECAP, OUT_Z_BYTECAP, INOUT_BYTECAP, INOUT_Z_CAP, INOUT_Z_BYTECAP, IN_Z_ARRAY,
   OUT_Z_ARRAY, INOUT_Z_ARRAY, _vsnprintf, __cdecl` — аннотации без Rust-эквивалента.
3. **`NDEBUG` → `cfg!(debug_assertions)`:** release-ветки макросов оценивают только предикат,
   аргументы сообщения не вызываются (как `( x )` в C). Сама `assert_msg` ассертит всегда.
4. **`construct` требует `T: Default`** (C value-init зануляет POD); **`copy_construct` требует `Clone`** (C copy-ctor).
5. **`COMPILE_TIME_ASSERT`** портирован формой fallback-ветки `MY_COMPILER_SUCKS`
   (трюк с длиной массива `[(); pred as usize]`), предикат — bool-константа.
6. **`SecureZeroMemory`** определён безусловно (на современном Win32 в C это WinAPI; эффект зануления тот же).
7. **Порт `strtools.h`** (следующий батч) должен зависеть от `w3_b211` и игнорировать SAL-аннотации в сигнатурах.

## FIX PASS W3-B211

- Ошибка: `expected item, found !` в `src/lib.rs:24` — строка doc-комментария `//!` была обрезана до голого `!`.
- Фикс (1 строка, семантика сохранена): `!` → `//!` (пустая строка документации под заголовком `# Compiler/platform macros`).
- Проверка: `cargo test` в `batches/W3-B211` — GREEN: 7 passed, 0 failed, 0 ignored; doc-tests 0.
- Тронут только `batches/W3-B211/` (`src/lib.rs`, этот `SUMMARY.md`).
