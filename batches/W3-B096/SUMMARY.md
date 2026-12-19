# W3-B096 — loader/resource.c (487 строк) -> Rust

Крейт `w3_b096` (edition 2021, zero deps), только `src/lib.rs` + `Cargo.toml`. Файлы вне `batches/W3-B096/` не трогались. PASS 1: cargo локально не гонялся (тест только в #[cfg(test)] внутри lib.rs, прогон — у оркестратора).

## DONE (реальная логика, 22 C-функции + типы)

Внутренние RES_* (в C static, здесь pub): `res_find_resource2`, `res_find_resource` (__TRY/page_fault в оригинале закомментирована — обработчика нет), `res_sizeof_resource`, `res_access_resource`, `res_load_resource`, `res_lock_resource`, `res_free_resource` — 7/7.

Публичные: `find_resource_a/w`, `find_resource_ex_a/w`, `load_resource`, `size_of_resource`, `access_resource`, `lock_resource`, `free_resource`, `load_string_w`, `load_string_a`, `load_message_a`, `enum_resource_types_a`, `enum_resource_names_a`, `enum_resource_languages_a` — 15/15. Порядок аргументов сохранён как в C, включая ловушку: публичные FindResourceA/W принимают (name, type), Ex-варианты — (type, name, lang), а PE_FindResourceExW получает (name, type).

Pure-реальное: hiword/loword, правило HIWORD!=0 для A->W конверсии (`needs_a_to_w_conversion`), `ansi_to_wide` (sign-extend i8->u16 как HEAP_strdupAtoW в ext.c:203, 0xFF->0xFFFF), нормализация netscape-id 0xFFFFxxxx (`normalize_special_resource_id`), ordinal RT_STRING `((id>>4)&0xffff)+1` с WORD-усечением, ходьба по STRINGTABLE (`string_entry_from_block`), копирование entry с C-семантикой min(buflen-1,len) и ветками buflen>1/<=0 (`copy_string_w_entry`), полный LoadStringA поверх трейтов (HeapAlloc->Vec, ветки buffer==NULL||buflen==0), парсинг MESSAGE_RESOURCE_DATA/BLOCK/ENTRY (LE), `find_message_entry` (блок по LowId..HighId, пропуск записей, Length==0 на пропуске -> 0), `load_message_a_from_data` с сохранёнными квирками: slen = Length включая заголовок при buffer=None, lstrcpynA копирует максимум i-1 символов. Глобалка `WINE_LanguageId=0x409` -> `WINE_LANGUAGE_ID: AtomicU16` + get/set. Структуры `HrsrcMap/HrsrcElem` (в C не используются) портированы как типы.

Тесты (22): mock-backend/converter в #[cfg(test)] — конверсия и swap name/type, 16-бит/нулевые гарды sizeof/load/access, enum passthrough, LoadStringW/A (full/query/truncate/buflen=0 -> -1/пустая запись/нет ресурса), LoadMessageA (parse/find/truncate/пустая запись -> return 4/zero-length walk/backend roundtrip с проверкой type=11,name=1), NullPeBackend, HrsrcMap.

## STUB (за трейтами, дефолты возвращают 0/None)

`PeResourceBackend` (9 методов): `lookup_hmodule` (MODULE32_LookupHMODULE -> opaque `usize`-токен wm), `find_resource_exw`, `sizeof_resource`, `load_resource` (wm: Option — C пробрасывает NULL в PE_LoadResource), `resource_data`/`resource_data_w` (LockResource-байты; время жизни среза привязано к &self), `enum_resource_types_a`/`names_a`/`languages_a` (PE_EnumResource*A). `WideToMultiByteConverter` (1 метод): CP_ACP-вариант WideCharToMultiByte с flags=0/NULL-дефолтов. `NullPeBackend` — пустая реализация.

## NEEDS

- Реальная реализация PeResourceBackend поверх PE_MODREF/wm (pe_resource.c): поиск по дереву ресурсов (ordinal vs `#n`-имена vs строки), PE_LoadResource возвращает указатель module+OffsetToData — срезы `resource_data*` потребуют interior-данных/RefCell или утечки, сейчас контракт `&[u8]/&[u16]` на &self.
- Enum A callbacks: типы — сырые FFI fn-указатели с `*mut i8` LPSTR; backend обязан владеть буферами и вызывать их.
- Настоящий WideCharToMultiByte CP_ACP (таблицы кодовых страниц).
- A->W: backend получает срезы без NUL-терминатора (C — LPCWSTR); FFI-адаптер должен терминировать. Отклонения безопасного порта: ANSI-аргумент в W-вызове reinterpretiтся LE-парами байтов (нечётный хвост отбрасывается) вместо каста указателя; Wide-аргумент в A-вызове идёт как Str вместо ANSI-reinterpret. OOB в блоках RT_STRING/MESSAGE_RESOURCE -> None/0 вместо C-UB; записи не пишутся за пределы фактического буфера при buflen>len буфера.
- LoadMessageA: Flags (в т.ч. MESSAGE_RESOURCE_UNICODE) игнорируются — как в C; текст режется по первому NUL внутри Length-4.
- printf про 16-бит hRsrc выкинут (библиотека); 16-бит по-прежнему возвращает 0.
- DEDUP (помечены в коде): WORD/DWORD/UINT/INT/LONG/WIN_BOOL/WCHAR/BYTE, HANDLE-алиасы HMODULE/HINSTANCE/HRSRC/HGLOBAL/HFILE (u32, non-STRICT Wine; LockResource-токен usize), ENUMRES*A callback-типы, MESSAGE_RESOURCE_* раскладки, RT_STRING=6/RT_MESSAGELIST=11, CP_ACP, HFILE_ERROR, WIN_TRUE/FALSE.
