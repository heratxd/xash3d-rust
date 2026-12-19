# W3-B112 — xash3d/loader/wine/pe_image.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/wine/pe_image.h` (83 строки) → `w3_b112`, edition 2021, zero deps, всё в `src/lib.rs`. PASS 1: только файлы, `cargo test` не запускался (центральный прогон оркестратора).

## API

Собственные типы заголовка (repr(C) точно, порядок/имена полей как в C):

- `PE_MODREF` (`pe_image.h:20-25`): `pe_import: PIMAGE_IMPORT_DESCRIPTOR`, `pe_export: PIMAGE_EXPORT_DIRECTORY`, `pe_resource: PIMAGE_RESOURCE_DIRECTORY`, `tlsindex: c_int`.
- `ELF_STDCALL_STUB` (`pe_image.h:59-72`): `#[repr(C, packed)]` (C: `struct WINE_PACKED`, `windef.h:457` = `__attribute__((packed))`); 12 полей `WORD/DWORD/BYTE` в исходном порядке, 26 байт, align 1 (байт-в-байт шаблон 32-битного машинного кода, оффсеты проверены в тестах через `addr_of!`); `Debug` — ручной impl через `read_unaligned` (derive для packed читал бы поля по ссылке).
- `ELF_MODREF` (`pe_image.h:74-77`): `dlhandle: *mut c_void`, `stubs: *mut ELF_STDCALL_STUB`.
- `DLLENTRYPROC` (`pe_image.h:57`): `extern "C" fn(HMODULE, DWORD, LPVOID) -> DWORD`.
- Макросы `PE_HEADER`/`PE_SECTIONS`/`RVA_PTR` (`pe_image.h:7-15`) → `unsafe fn pe_header`/`pe_sections`/`rva_ptr`: `pe_header` читает `e_lfanew` из DOS-заголовка (`read_unaligned`), `pe_sections` = `&OptionalHeader + FileHeader.SizeOfOptionalHeader`, `rva_ptr(module, rva)` = `module + rva` (в C макрос подставлял поле заголовка целиком — здесь RVA передаётся значением, поле читает вызывающий).

Объявления функций (блок `extern "C"`, 25 шт., имена и параметры дословно): `PE_unloadImage`, `PE_FindExportedFunction`, `PE_FindFunctionName`, `PE_FindNearFunctionName`, `PE_EnumResourceTypesA/W`, `PE_EnumResourceNamesA/W`, `PE_EnumResourceLanguagesA/W`, `PE_FindResourceExW`, `PE_SizeofResource`, `PE_LoadLibraryExA`, `PE_UnloadLibrary`, `PE_LoadResource`, `PE_LoadImage`, `PE_CreateModule`, `PE_CreateProcess`, `PE_InitTls`, `PE_InitDLL`, `GetResDirEntryA/W`, `ELF_LoadLibraryExA`, `ELF_UnloadLibrary`, `ELF_FindExportedFunction`.

Тесты (7): раскладка `PE_MODREF`/`ELF_MODREF` (оффсеты полей, NULL-инициализация); `ELF_STDCALL_STUB` = 26 байт packed, оффсеты всех 12 полей, ручной `Debug`; файловые раскладки PE (`IMAGE_DOS_HEADER` 64 / `e_lfanew`@0x3c, `IMAGE_FILE_HEADER` 20, `IMAGE_OPTIONAL_HEADER` 224, `IMAGE_NT_HEADERS` 248 / `OptionalHeader`@24, `IMAGE_SECTION_HEADER` 40 / `Misc`@8 / `Characteristics`@36); union `Misc` алиасинг `PhysicalAddress`↔`VirtualSize`; `pe_header`/`pe_sections`/`rva_ptr` на синтетическом образе в памяти; размеры dedup-скаляров и колбэков. Extern-функции в тестах не вызываются.

## NEEDS

- Определения функций не портированы (в заголовке их нет): линковка должна предоставить оригинальные C-объекты лоадера (`xash3d/loader/wine/pe_image.c` и др.) — `PE_*`/`ELF_*`/`GetResDirEntry*` выше; без линковки обращения к ним дадут undefined symbol, сам крейт собирается как библиотека объявлений.
- Dedup-типы (помечены `integrator: dedup` в коде, свести с каноническими windef/winnt/winbase-портами): скаляры `DWORD`/`LONG`/`UINT`/`WORD`/`BYTE`/`WIN_BOOL`/`CHAR`/`WCHAR`/`LRESULT` и указатели `LPSTR`/`LPCSTR`/`LPWSTR`/`LPCWSTR`/`LPBYTE`/`LPVOID` (`wine/windef.h`), хэндлы `HANDLE`/`HINSTANCE`/`HMODULE`/`HGLOBAL`/`HRSRC` (ветка без `STRICT`: `HANDLE`=`UINT`, `windef.h:164,274,288,290`), колбэки `FARPROC` (`windef.h:307`), `ENUMRESTYPEPROC*`/`ENUMRESNAMEPROC*`/`ENUMRESLANGPROC*` (`winbase.h:808-813`), полные PE-заголовки `IMAGE_DOS_HEADER`/`IMAGE_FILE_HEADER`/`IMAGE_DATA_DIRECTORY`/`IMAGE_OPTIONAL_HEADER`/`IMAGE_NT_HEADERS`/`IMAGE_SECTION_HEADER`(+union `IMAGE_SECTION_HEADER_Misc`) и константы `IMAGE_NUMBEROF_DIRECTORY_ENTRIES=16`/`IMAGE_SIZEOF_SHORT_NAME=8` (`wine/winnt.h`).
- Непрозрачные заглушки (только за указателем, вместо полных определений): `IMAGE_IMPORT_DESCRIPTOR`/`IMAGE_EXPORT_DIRECTORY`/`IMAGE_RESOURCE_DIRECTORY` (полные — `winnt.h:1624/1592/1858`), `SECURITY_ATTRIBUTES`/`STARTUPINFOA`/`PROCESS_INFORMATION` (`winbase.h:162/639/670`), `wine_modref` (`wine/module.h`; алиас `WINE_MODREF` = мост к W3-B103).
- Ширина `DWORD`/`LONG`: здесь Win32 ABI (u32/i32, прецедент W3-B106), а не хостовый LP64 `c_ulong`/`c_long` (прецеденты W3-B102/B103/B111). На ILP32-хосте loader'а разницы нет; при линковке с LP64-объектами и при dedup свести к одной конвенции — от этого зависят и сигнатуры `extern`-функций (`flags: DWORD` и т.п.), и `FARPROC`-возврат (`LRESULT`).
- `CALLBACK` = `__stdcall`: на x86_64 пуст (`extern "C"`), на i386-цели колбэки/`DLLENTRYPROC`/`FARPROC` потребуют `extern "stdcall"`.
- `PE_InitDLL`: параметр C назван `type` — в Rust это `type_` (в сигнатуре `extern`-блока имя параметра на ABI не влияет).

## FIX PASS: было 5 passed / 2 failed → стало 7 / 0

Суд по C (`xash3d/loader/wine/pe_image.h:20-25`, `winnt.h:1349-1363`): реализация не виновата, обе раскладки верны, чинил только тесты в `src/lib.rs`:

- `pe_modref_layout`: тест требовал `size_of::<PE_MODREF>() == 3*ptr + 4` (28 на 64 бита), но C `struct { PIMAGE_*×3; int tlsindex; }` — `repr(C)` с хвостовым паддингом до выравнивания указателя: 28 → 32. Фикс: ожидание через `align_up(3*ptr + size_of::<c_int>(), align_of::<PE_MODREF>())`.
- `section_header_misc_union_aliases`: тест ошибочно сравнивал `Misc::default()` (0) с `s.Misc` (0x1234_5678) через `assert_eq!`. Фикс: равенство с тем же `VirtualSize: 0x1234_5678`, `assert_ne!` с `default()` и равенство `default()` с `VirtualSize: 0` (PartialEq у union читает тот же DWORD — алиасинг `PhysicalAddress`↔`VirtualSize` из `winnt.h:1351-1354` подтверждён первой же проверкой).

Проверка: `cargo test` — 7 passed / 0 failed / 0 ignored (+0 doc-tests), GREEN. Тронута только эта папка (+ лог `## W3-B112` в `BATCH_TEST_REPORT2.md`).
