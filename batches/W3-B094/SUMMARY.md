# W3-B094 — pe_resource.c → Rust

Источник: `xash3d/loader/pe_resource.c` (396 строк, 12 функций).
Крейт: `w3_b094`, edition 2021, ноль зависимостей, `src/lib.rs` (1158 строк с тестами).

## Done (реальный парсинг по байтам)

В C `root`/`resdirptr` — сырые указатели; в Rust root — `&[u8]`, все возвраты —
смещения от начала resource dir. Границ в C нет, здесь битый/обрезанный буфер
даёт `None`/`false` вместо краша.

- Структуры (winnt.h, LE): `ImageResourceDirectory` (16б),
  `ImageResourceDirectoryEntry` (8б, битовые NameIsString/NameOffset/Id,
  DataIsDirectory/OffsetToDirectory), `ImageResourceDirStringU`,
  `ImageResourceDataEntry` (16б) — у каждой `parse(bytes, offset)`.
- `get_res_dir_entry_w`: named-ветка (length + wcsnicmp без учёта регистра,
  NameOffset = биты 0..30 без проверки NameIsString — как в C), id-ветка
  (сравнение полного DWORD `u1.Name`), `#123` (обрезка до 9 символов буфером
  на 10, atoi с пробелами/знаком), allowdefault только при id==0 → первая id-запись.
- `get_res_dir_entry_a`: Narrow байты → wide (байт как u16), Id как есть.
- `pe_find_resource_ex_w`: type → name → lang; при промахе языка — fallback
  `(LPCWSTR)0` с allowdefault (LANG_NEUTRAL); возврат — смещение data entry.
- `pe_load_resource` (OffsetToData; `_for_module` прибавляет базу),
  `pe_sizeof_resource` (Size). 0 при пустом hRsrc — как в C.
- Перечисления types/names/languages A и W: named+id подряд как в таблице,
  колбэк `false` прерывает, ноль записей возвращает `false` (ret стартует FALSE).
  Языкам отдаётся младшее слово `u1.Id`. Порядок хода в EnumLanguages
  (сначала name-в-корне, потом type — наоборот от FindResource) сохранён
  дословно из C и покрыт тестом.

Всего публичных свободных функций: 21 (12 функций C + 9 `_for_module` обёрток),
4 `parse`, 10 тестов, все проходят (`cargo test`, 0 варнингов).

Отклонения от сырого C (все — UB/баги оригинала, задокументированы в коде):
named-значения колбэков W отдаются чистым рядом `NameString` (в C туда уходит
указатель на `IMAGE_RESOURCE_DIR_STRING_U` целиком, с префиксом Length);
`#id` ≥ 0x10000 идёт в ID-lookup вместо рекурсии по мусорному указателю;
WtoA для кодовых единиц > 0xFF даёт `?` вместо CP_ACP.

## Stub

- `ModuleLookup` (trait) + `PeModule { resource, module_base }` + `hmodule32_to_pe_modref`:
  замена `MODULE32_LookupHMODULE`/`WINE_MODREF`/`PE_MODREF`. `None` = не PE-модуль
  или пустой `pe_resource` (C сводит оба случая к FALSE/0).
- `_for_module` обёртки всех функций поверх трейта, сигнатуры колбэков повторяют C
  (hmod, type, name/lang, lparam), lparam: `Copy`.

## NEEDS

- Реальный резолвер модулей loader'а: `MODULE32_LookupHMODULE` → `WINE_MODREF`
  (проверка `type == MODULE32_PE`), `PE_MODREF.pe_resource`, база `module`.
- При слиянии батчей заменить dedup-типы общими: PE-структуры из winnt.h/pe_image.h,
  `ResourceName`/`ResourceNameA`, `PeModule`.
- Точность конверсии A↔W: сейчас Latin-1-расширение/`?`; нужен CP_ACP
  (HEAP_strdupAtoW/WtoA) при подключении к реальному heap.
- Полноценный Unicode `wcsnicmp` (сейчас towlower по одной кодовой единице, first-char).
- Если вызывающим нужен именно HANDLE-указатель в реальный образ, а не смещение —
  привязка к загруженному образу делается снаружи (смещение + база).
