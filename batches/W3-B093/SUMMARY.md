# W3-B093 — порт `xash3d/loader/pe_image.c` (1089 строк)

Пакет `w3_b093`, edition 2021, zero deps, только `src/lib.rs`. Локально: `cargo test` — 10 passed.

## Реализовано (REAL, byte-exact LE PE32)

Парсинг поверх `&[u8]`/`&mut [u8]`; в загруженном образе RVA — прямой индекс (C `RVA(x)=load_addr+x`):

- `parse_dos_header` / `parse_file_header` / `parse_optional_header` / `parse_nt_headers` (PE_HEADER: DOS.e_lfanew), `NtHeaders::sections_offset` (PE_SECTIONS), `parse_sections` (40 байт/секция, union Misc.VirtualSize).
- `calc_vma_size` / `calc_vma_size_from_sections` — static из C, дословно.
- `plan_load_image` — проверки PE_LoadImage в исходном порядке: DOS-сигнатура → PE-сигнатура → machine==I386 (`machine_name` — switch из C) → lowest_va/rawsize (UNINITIALIZED-секции пропущены для rawsize) → file_size<rawsize → entrypoint ниже lowest (`aoep_below_lowest`) → version word `(MajorSubsystem&0xff)<<8|Minor`.
- Экспорт: `parse_export_directory`, `parse_exports` (functions/names/ordinals), `dump_exports` (пропуск нулевых, forwarded при `rva_start<=f<=rva_end` включительно) + `format_export_dump_row`.
- `find_exported_function_pure` — PE_FindExportedFunction: бинарный поиск (min/max как в C) + линейный fallback (`ExportSearch::LinearFallback`), ordinal `LOWORD-Base`, snoop-ename для ordinal, нулевая функция → NotFound, forwarded при `addr<rva_start||addr>=rva_end` наоборот, модуль <256 байт. `ExportQuery::OrdinalRaw`/`raw_word_is_name` (HIWORD).
- `pe_find_function_name`, `pe_find_near_function_name` (исходная логика `name[j-1]`, last_func).
- Импорт: `parse_import_descriptor`, `parse_import_by_name` (hint+name), `parse_imports` (MS: список из OFT; Borland: из FT), `import_count_and_detection` (детект по первой Characteristics).
- `fixup_imports` — настоящий: подсчёт nDeps, запись IAT в загруженный срез, MS/Borland ветки, ordinal/by-name через PeHost.
- Релоки: `parse_base_relocations`, `do_relocations(image, reloc_rva, load_addr)` — delta из ImageBase образа, HIGH/LOW/HIGHLOW патч реально, ABSOLUTE пропуск, HIGHADJ/MIPS/unknown → `ignored_types`.
- `fill_loaded_image` / `map_file_image_to_loaded` (модель dommap-цикла: заголовки + raw-секции в SizeOfImage).
- Оркестрация поверх PeHost: `pe_load_image` (mapping→проверки→shared-хак→preferred alloc→reloc при неудаче→dommap заголовков/секций→зануление page-tail→relocs→unmap; cleanup на ошибках как C error:), `pe_create_module` (export/import/resource RVA, tlsindex=-1, флаги builtin/DONT_RESOLVE/AS_DATAFILE, modname после последнего `\`, ignored-directories 3,4,6,7,8,10,11,12,13,14,15, dump_exports, fixup_imports при флагах), `pe_load_library_ex_a` (+`_modref` обёртка; ERROR_OUTOFMEMORY при ошибках), `pe_unload_library`, `pe_init_dll` (DllMain из экспорта → иначе AddressOfEntryPoint; DLL+entrypoint гейт), `extend_stack_for_dll_alloca` (Vec-резерв 0x20000 + запись 0x1234).
- `RecordingPeHost` — записывающий PeHost (fake alloc/dommap/open/lookup/entry) для тестов оркестрации.

## REALIZATION (W3-B093)

- До: 19 реальных паникующих макросов-заглушек в дефолтах trait `PeHost` (src/lib.rs:805–825) + 2 упоминания в комментариях; итого 21 совпадение по grep до правки.
- После: 0. Все 19 дефолтов заменены на нейтральные тела по сигнатуре: `Option<…>` → `None`, `bool` → `false`, `u32` → `0`, `()` → пустое тело. Упоминания в комментариях (шапка lib.rs, заголовок trait) переписаны.
- Конкретная реализация `RecordingPeHost` (все 19 методов переопределены) не тронута; отдельной Linux-реализации `PeHost` в пакете нет — только она. API и тесты сохранены.

## Stub: trait `PeHost` (методы по умолчанию — нейтральные тела)

19 методов: `create_file_mapping` (CreateFileMappingA), `unmap_view_of_file`, `virtual_alloc`, `virtual_free`, `file_dommap`, `shared_image_at` (IsBadReadPtr+memcmp shared-хака), `getpagesize`, `close_fd`, `set_last_error`, `open_read` (open/read), `lookup_external`, `lookup_external_by_name`, `find_module` (MODULE_FindModule), `get_proc_address`, `extend_stack_for_dll_alloca`, `call_dll_entry` (вызов DllMain), `heap_free_modref`, `free_string`, `heap_free_deps`.

## NEEDS (dedup / интеграция)

- Типы `dedup` в lib.rs: `DosHeader`, `FileHeader`, `OptionalHeader32`, `NtHeaders`, `SectionHeader`, `DataDirectory`, `ExportDirectory`, `ParsedExports`, `ImportDescriptor`, `ImportByName`, `BaseRelocationBlock`, `WineModRef` (+поля PE_MODREF: pe_export/import/resource RVA, tlsindex), `Module32Type`, `PeError`, константы сигнатур/machine/directory-entry/reloc/DLL_*/WINE_MODREF_* и `ERROR_OUTOFMEMORY=14` (значение этого дерева wine/winerror.h; в стандартном Win32 это 8 — сверить при интеграции).
- Реальный PeHost на OS: mmap/VirtualAlloc/dommap с записью в настоящую память по load_addr (здесь dommap-данные моделируются `fill_loaded_image` в срез); lookup внешних символов реестром модулей процесса.
- Ветки/нюансы оригинала не перенесены или сделаны безопасными:
  - `#ifdef NOEXEC` ветка PE_LoadImage (dommap(-1)+read) не портирована — только `#else`.
  - PE32+ (optional magic 0x20b) отдельно не парсится (C-код тоже PE32-only по структурам).
  - Отрицательный ordinal в FindExportedFunction: в C — UB (проверяется только верхняя граница) → здесь `NotFound(NegativeOrdinal)`.
  - FindNearFunctionName при j=0 читал бы `name[-1]` (UB) → здесь None.
  - `do_relocations` при SizeOfBlock<8: в C count уходит в минус → здесь `InvalidRelocBlockSize`.
  - `fixup_imports`: `wm->deps` в C выделяется, но слоты не заполняются — здесь `deps` пуст, выставлен только `n_deps`.
  - DataDirectory за пределами SizeOfOptionalHeader: здесь нули, в C читались бы следующие байты образа.
  - TRACE/WARN/FIXME логирование опущено (семантика — флагами/отчётами: `aoep_below_lowest`, `ignored_directories`, `RelocReport`).
  - `pe_load_library_ex_a`: strncpy(256) при длинном имени в C оставляет буфер без NUL (UB) — здесь усечение до 256 байт.
  - PE_CreateModule в C при ошибке fixup_imports возвращал NULL (fixup всегда 0) — здесь ошибка пробрасывается как `Err`.
- Enum-resource функции из pe_image.h в этот .c не входят (другой файл) — не портированы.
