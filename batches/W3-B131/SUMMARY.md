# W3-B131 — CFGScript (mainui) → Rust

Источник: `xash3d/mainui/CFGScript.cpp` (372) + `CFGScript.h` (77).
Пакет `w3_b131`, edition 2021, ZERO deps, один `src/lib.rs` (1125 строк, 10 тестов).

## API done (реально)

Типы/константы (`CFGScript.h`):
- `MAX_STRING=256`, `CVAR_USERINFO=BIT(1)=2`, `CVARTYPES=[NULL,"BOOL","NUMBER","LIST","STRING"]`
- `CvarType` (`cvartype_t`): `T_NONE=0,T_BOOL=1,T_NUMBER=2,T_LIST=3,T_STRING=4,T_COUNT=5`, `from_i32/to_i32/name`
- `ScrVarListEntry` (`scrvarlistentry_t/_s`): `sz_name, fl_value, next: Option<Box<…>>`
- `ScrVarList` (`scrvarlist_t`): `i_count, p_entries, p_array: Vec<String>, p_model`
- `ScrVarNumber` (`scrvarnumber_t`): `f_min, f_max`
- `ScrVarDef` (`scrvardef_t`): `flags, name, value, desc, number, list, cvar_type, next`
- `ParserState` (`parserstate_t`): `buf:&[u8]`-остаток, `token[256]`, `filename`; `token_str()`, `byte_offset()`

Парсер (`CFGScript.cpp`, логика 1:1):
- `CSCR_ExpectString(ps, engine, expect, skip, error)` — `stricmp`, peek при `skip=false`, лог при `error`
- `CSCR_ParseType` — перебор `BOOL/NUMBER/LIST/STRING` peek-ом, `Bad type` → `T_NONE`
- `CSCR_ParseSingleCvar` — `name { desc { TYPE … } { default } [SetInfo] }`;
  NUMBER: `fMin/fMax=atof`; LIST: entries до `}`, `szValue[64]`, после успеха `p_array`+`p_model`; error → очистка LIST
- `CSCR_ParseHeader` — `VERSION 1 DESCRIPTION INFO_OPTIONS|SERVER_OPTIONS {`
- `CSCR_LoadDefaultCVars(engine, file) -> (Option<Box<ScrVarDef>>, i32)` — как C `(list,*count)`:
  пустой/незагружаемый → `(None,0)`, частичный список при ошибке возвращается,
  лимит `count>1024`, проверка extra-tokens, диагностика `byte offset, token`
- `CSCR_FreeList(Option<Box<ScrVarDef>>)` — drop цепочки
- snake_case алиасы всех функций (`expect_string`, `parse_type`, `parse_single_cvar`, `parse_header`, `load_default_cvars`, `free_list`)
- `load_default_cvars_from_bytes(engine, name, &[u8])` — тот же путь без FS
- `c_atof` — C-совместимый разбор числового префикса (знак/дробь/экспонента/inf/nan, мусор → 0.0)

Движок (dedup-трейт + локальная реализация):
- `trait CfgScriptEngine`: `com_parse_file / com_load_file / com_free_file / con_dprintf / localize`
- `LocalCfgEngine`: `com_load_file` = `std::fs::read`, `con_dprintf` = `eprint!`
- `com_parse_file_impl` / `COM_ParseFile` — реальный порт `COM_ParseFile` из `engine/common/common.c`
  (skip whitespace + `//`-комментарии, quoted с `\"`, одиночные `{ } ( ) ' ,`, regular word, NULL на EOF в skipwhite)
- `CStringArrayModel` (dedup, минимальный): `new(Vec<String>)`, `from_strs`, `GetText/get_text`, `GetRows/get_rows`, `Update` no-op

Тесты (10): BOOL/NUMBER/STRING+SetInfo, LIST+pArray/pModel+локализация, bad version, missing file,
bad DESCRIPTION vs SERVER_OPTIONS, bad type, LIST-cleanup на обрыве, extra tokens, empty/header-only,
COM_ParseFile quotes/comments/single-chars, c_atof префиксы, FreeList.

## Stub / отклонения safe-порта

- `localize()` по умолчанию тождественная (в `LocalCfgEngine` не переопределена) — настоящая `L()` нужна от движка.
- `pLast` не хранится: append обходом цепочки (на cfg-размерах незаметно).
- Union `number|list` в C → в Rust оба поля, валидно поле по `cvar_type`.
- Error-путь LIST: `i_count=0`, `p_entries=None`, `p_array` пуст, `p_model=None`
  (в C после `delete[]` указатели висячие, `iCount` не сбрасывался).
- Токен-буферы C без проверки границ → Rust обрезает до `len-1`+NUL, вход потребляется целиком.
- `CStringArrayModel` владеет копией строк (C хранит указатель на `pArray`);
  `GetText(line>=count)` → `""` (в C `line==count` — OOB-чтение).
- Регистрация cvars НЕ делается: в C вызов `Cvar_Get(...)` закомментирован (строка 304) — парсер только читает.

## NEEDS (интегратору)

1. `CfgScriptEngine` → канонический `EngFuncs`: свести `com_parse_file` с каноничным портом
   `COM_ParseFile` (`engine/common/common.c`), `com_load_file/com_free_file` — с FS движка,
   `con_dprintf` — с консолью; `localize` — с настоящей `L()`/таблицей локализации.
2. `CStringArrayModel` → каноническую `mainui/model/StringArrayModel.h`
   (вариант `(const char**,int)`; при необходимости — вариант `const char*+offset+count`).
3. Проверить dedup констант `MAX_STRING=256` и `BIT(1)` с каноническими определениями движка.
4. Вызывающая сторона (вне этого файла): регистрация распарсенных cvars по умолчанию — в C она закомментирована.

PASS 1: только запись файлов, `cargo test` не запускался (центральный прогон — оркестратор).

## W3-B131 — E0384 cannot assign twice to immutable c

- Фикс: `src/lib.rs:179` `let c: u8;` → `let mut c: u8;` (присваивание в skipwhite-цикле, строка 185). Других изменений нет.
- Верификация: `cargo test` в `batches/W3-B131` — GREEN: 10 passed; 0 failed; 0 ignored (doc-tests: 0).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `CFGScript.cpp/.h`: REAL парсер (типы cvar, tokenize,
load/parse) за `CfgScriptEngine` трейтом. Заглушки/отклонения:
`localize()` по умолчанию тождественная (настоящая `L()` — движок),
`CStringArrayModel::Update` no-op, `pLast` не хранится (append обходом).
Интегратор: `CfgScriptEngine` → канонический `EngFuncs` (W3-B135:
`COM_LoadFile/COM_ParseFile/COM_FreeFile/Con_DPrintf`) + `L()` из B139.
Тесты: `10 passed; 0 failed; 0 ignored` (baseline).

