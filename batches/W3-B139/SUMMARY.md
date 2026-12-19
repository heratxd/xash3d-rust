# W3-B139 — MenuStrings.h/.cpp → Rust (PASS 1)

## Файлы
- `Cargo.toml` — package `w3_b139`, edition 2021, zero deps.
- `src/lib.rs` — порт, всё в одном файле.
- `SUMMARY.md` — этот файл.

## Done (реальная логика, данные дословно)
- **IDS-таблица**: все 596 `#define IDS_*` из `MenuStrings.h` как `pub const …: i32`
  (значения 1..=600, дырки 310/458/551/582 сохранены, `IDS_LAST = 600`).
- **Дефолтная `MenuStrings[600]`** из `.cpp`: `DEFAULT_MENU_STRINGS`
  (`build_default_menu_strings()`, const fn): 600 слотов `""`, непустых ровно 14 —
  132 `Display mode`, 171, 184, 188, 189, 191, 192, 193, 234, 236, 240, 400, 402, 530
  (все строки verbatim, включая `\n` в 234/240).
- **`Com_HashKey`** (`com_hash_key`/`com_hash_key_bytes`): `(hash + i) * 37 + tolower(b)`,
  wrapping u32, `% hashSize`, обрезание на NUL.
- **Словарь** (`LocalizationDictionary`, 256 бакетов): `Dictionary_Insert`
  (stricmp-replace на месте, иначе prepend в голову бакета),
  `Dictionary_FindInBucket`/`Dictionary_GetBucket`, `Localize_Free` = `clear()`.
- **`L()`** (`MenuStringsState::l`): срез одного ведущего `#`, поиск в словаре,
  фолбэк — вход уже без `#` (как `szStr++` в C).
- **`UI_InitAliasStrings`**: 7 алиасов (`ALIAS_STRINGS`, verbatim), пропуск
  предзаполненных слотов, формат из словаря `StringsList_<idx>` иначе дефолт,
  `sprintf_menu` (минимальный `%s`/`%%`), запись и в таблицу, и в словарь.
- **`UTFToCP1251`** (`utf_to_cp1251`, алиас `UTFToCP1251`): побайтовый порт 1:1 —
  lead ≥0xF8 пропуск, backslash перед не-backslash пропуск, CP1252-хак
  `0x80..=0xFF`, кириллица `0x410..=0x44F`, `table_cp1251`
  (перенесена из `Utils.cpp`, 64 значения verbatim, `TABLE_CP1251`),
  неизвестные кодпоинты теряются. Плюс `utf_to_cp1251_bytes` (без алиасинга).
- **`Localize_AddToDictionary`**: `resource/<name>_<lang>.txt`, UTF-16LE после BOM
  (`len/2-1` юнитов, принудительный терминатор) → UTF-8 (`q_utf16_to_utf8*`,
  политика REPLACE `'?'`=63, `Q_IsValidUChar32` — локально с unicode_strtools),
  разбор `lang { Language .. Tokens { k v } }` с теми же сообщениями об ошибках
  (`Localize_AddToDict: ...`), счётчик слов возвращается.
- **`Localize_Init`**: `exec mainui.cfg\n`, очистка словаря, прелоад
  `StringsList_<i>` для непустых дефолтов, fallback языка `english`,
  загрузка mainui/gameui/valve (пропуск совпадающего с gamedir) + безусловная
  загрузка `<gamedir>`.
- **`UI_LoadCustomStrings`**: `gfx/shell/strings.lst`, пары `<digit><token>`;
  не-цифра/вне `0..=599` — пропуск; затем Localize_Init + InitAliasStrings.
- **`UI_FreeCustomStrings`**, **`COM_ParseFile`** (`com_parse_file`: пробелы,
  `//`-комменты, кавычки с `\"`, одиночные `{}()',`, слова) — реальные, локальные.
- Состояние: `MenuStringsState { strings: [String;600], dictionary, disable_fwgs_extensions }`.

## Stub / нет (engine deps → trait, помечены dedup)
- `MenuStringsEngine` (dedup → канонический `EngFuncs`): `load_file`
  (`COM_LoadFile`; `COM_FreeFile` = drop Vec), `get_cvar_string`, `client_cmd`
  (арг. TRUE опущен), `con_printf`, `game_info` → `GameInfo { title, gamefolder }`
  (dedup → `gameinfo_t` / `gMenu.m_gameinfo`).
- `UChar16`/`UChar32` (dedup → канонические из unicode_strtools).
- Глобалок в Rust нет: интегратор держит один `MenuStringsState` и прокидывает
  в вызовы `L`/загрузку.

## NEEDS (интегратор)
1. Свести `MenuStringsEngine`/`GameInfo`/`UChar16`/`TABLE_CP1251` с каноническими engine-типами.
2. Режим `XASH_DISABLE_FWGS_EXTENSIONS`: CP1251-байты декодируются в Unicode
   (`cp1251_bytes_to_string`) — если движку нужен именно байтовый CP1251 на выходе,
   хранить словарь/таблицу как `Vec<u8>` (сейчас `String`; UTF-8 ветка чистая).
3. Безопасные отклонения от C (UB/overflow, отмечены в doc):
   token-буферы 1024/4096 и `filename[64]`/`buf[256]`/`token[1024]` не truncatятся;
   чтение за EOF в `memcpy(autf16, pFileBuf+2, len-1)`; `sprintf` без лимита 1024;
   `Localize_Free` обнуляет бакеты (в C висячие указатели).
4. `Q_UTF16ToUTF8` — локальный минимум (суррогаты + валидность); полный порт
   unicode_strtools не входит в эту пару.

## Тесты (в lib.rs, `#[cfg(test)]`)
18 тестов: константы и дырки, дефолты (ровно 14 непустых), хеш, словарь,
`L`, алиасы (дефолт/preset/словарный формат), sprintf, UTFToCP1251
(ASCII/backslash/кириллица/CP1252/table/len/maxout), CP1251-decode,
COM_ParseFile, UTF16→UTF8, Localize_AddToDictionary (ok/нет файла/битый заголовок),
полный load flow на mock-движке, fallback языка, CP1251-режим.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `MenuStrings.h/.cpp`: REAL — 596 IDS констант, дефолтный
словарь (14 непустых), хеш/L()/sprintf/UTF16→UTF8/CP1251. Заглушек нет;
движок за `MenuStringsEngine` трейтом (дефолты no-op по контракту).
Интегратор: `MenuStringsEngine` → `EngFuncs` W3-B135,
`GameInfo{title,gamefolder}` свести с каноном; фасад главного меню (B127)
зовёт `localize` = этой сборке `L()`.
Тесты: `18 passed; 0 failed; 0 ignored` (baseline).

