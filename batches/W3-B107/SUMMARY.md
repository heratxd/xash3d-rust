# W3-B107 — xash3d/loader/wine/module.h

Источник: `/home/heratxd/dev/xash3drust/xash3d/loader/wine/module.h` (150 строк). Wine module header (MPlayer heritage): NE-сегменты/entry-таблица, self-loading заголовок, параметры LoadModule 16/32, внутреннее представление 32-битных модулей (`WINE_MODREF`/`modref_list`), флаги, макросы NE-таблиц, декларации `module.c`/`resource.c`.

Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Зависимостей: 0 (edition 2021, пакет `w3_b107`). PASS 1: только файлы; центральный `cargo test` — за оркестратором.

## API done

Структуры (`#[repr(C)]`, поля/порядок/типы 1-в-1; `pshpack1` -> `packed(1)`):

- `ET_ENTRY` (packed(1) из-за `WINE_PACKED` на `offs`: размер 5, `offs` @3) — `type/flags/segnum/offs`.
- `ET_BUNDLE` — `first/last/next` (WORD×3, размер 6).
- `SEGTABLEENTRY` — `filepos/size/flags/minsize/hSeg` (WORD×5, размер 10).
- `SELFLOADHEADER` (packed(1)) — `version/reserved/BootApp/LoadAppSeg/reserved2/MyAlloc/EntryAddrProc/ExitProc/reserved3[WORD;4]/SetOwner` + `SELFLOADHEADER_VERSION = 0x3041` («A0» из комментария).
- `LOADPARAMS16` (packed(1)) — `hEnvironment/ cmdLine/showCmd/reserved` (размер 14: u16 + 3×u32 SEGPTR).
- `LOADPARAMS` (packed(1)) — `lpEnvAddress/lpCmdLine/lpCmdShow: *mut UINT16/dwReserved`.
- `WINE_MODREF` (`wine_modref` — алиас тега) + union `Binfmt { pe: PE_MODREF, elf: ELF_MODREF }` — `next/prev/type: MODULE32_TYPE/binfmt/module/nDeps/deps/flags/refCount/filename/modname/short_filename/short_modname`; ручной `Debug` (union не печатается — активную ветку знает вызывающий по `type`).
- `modref_list` (`modref_list_t` — алиас) — `wm/next/prev`.
- Непрозрачные `NE_TYPEINFO`/`NE_NAMEINFO` (теги `resource_typeinfo_s`/`resource_nameinfo_s`): неполные типы C, здесь zero-size маркеры.

Enum/константы:

- `MODULE32_TYPE` (`#[repr(i32)]`, размер 4 как C `int`): `MODULE32_PE=1`, `MODULE32_ELF=2`, `MODULE32_ELFDLL=3`.
- Флаги `WINE_MODREF_*`: INTERNAL=0x1, NO_DLL_CALLS=0x2, PROCESS_ATTACHED=0x4, LOAD_AS_DATAFILE=0x10, DONT_RESOLVE_REFS=0x20, MARKER=0x8000_0000 (все `u32`; в C литералы знакового `int`).

Макросы NE (функции `unsafe`, смещение параметром — см. NEEDS про `NE_MODULE`):

- `NE_SEG_TABLE(base, seg_table) -> *mut SEGTABLEENTRY`
- `NE_MODULE_TABLE(base, modref_table) -> *mut WORD`
- `NE_MODULE_NAME(base, fileinfo) -> *mut BYTE` (указатель на `OFSTRUCT.szPathName` по смещению из `offset_of!`)

Декларации (только сигнатуры, `extern`-блоки; определения — `module.c`/`resource.c`):

- `extern "C"`: `MODULE_GetProcAddress(HMODULE, LPCSTR, WIN_BOOL) -> FARPROC`, `MODULE32_LookupHMODULE(HMODULE) -> *mut WINE_MODREF`, `MODULE_FindModule(LPCSTR) -> *mut WINE_MODREF`, `MODULE_FindNearFunctionName(FARPROC) -> *mut WINE_MODREF`.
- `extern "system"` (WINAPI): `AccessResource(HMODULE, HRSRC) -> INT`.

## Типы (dedup, локальные)

- windef.h: `BYTE=u8`, `WORD=u16`, `DWORD=u32`, `UINT16=u16`, `INT=i32`, `WIN_BOOL=i32`, `LONG=LRESULT=i32`, `CHAR=c_char`, `LPSTR/LPCSTR`, `SEGPTR=DWORD`, `HANDLE16=UINT16`, `HGLOBAL16=HANDLE16`, `HMODULE/HRSRC=*mut c_void` (как W3-B089), `FARPROC/FARPROC16 = Option<extern "system" fn() -> LRESULT>` (CALLBACK пуст вне i386, windef.h:84-100).
- pe_image.h: `PE_MODREF` (поля 1-в-1, `PIMAGE_*` — пока `*mut c_void`), `ELF_MODREF`, непрозрачный `ELF_STDCALL_STUB`.
- winbase.h: `OFSTRUCT` (поля 1-в-1) + `OFS_MAXPATHNAME=128` + `LPOFSTRUCT` — нужен только макросу `NE_MODULE_NAME`.

## NEEDS

- Dedup при склейке: все типы выше заменить каноническими из windef/pe_image/winbase батчей; в первую очередь — реальная форма `HMODULE` (здесь `*mut c_void` по прецеденту B089; в не-STRICT windef.h это `UINT`), ширина `DWORD/LONG` (`u32`/`i32` — win32-семантика соседних батчей, не host `unsigned long`/`long`), `FARPROC16` (здесь `Option<fn>`, канон — за windef-батчем), `PIMAGE_*` (здесь `*mut c_void`), `ELF_STDCALL_STUB` (здесь opaque, полный packed-26-байт — батч pe_image.h), `OFSTRUCT`.
- `WINE_MODREF`/`modref_list` дублируют минимальные версии из W3-B089 (`WineModRef`/`ModRefList`) — при склейке оставить полную (эту), B089-совместимые имена при необходимости дать алиасами.
- `NE_MODULE` в снимке `loader/` не определён (макросы ссылаются на `->seg_table/modref_table/fileinfo` несуществующей здесь структуры): макросы NE_* сделаны смещение-параметром. Если интегратор заведёт `NE_MODULE` (батч module.c/resource.c), обернуть в методы/адаптер.
- `NE_TYPEINFO`/`NE_NAMEINFO` — incomplete в оригинале и в снимке репо; дать реальное наполнение, когда появится батч resource.c с определениями `resource_*info_s`.
- Размеры указательных полей host-зависимы (как в `-m32`/`-m64` C): `SELFLOADHEADER` на 64-бит хосте = 4 + 7×8 + 8 = 68 (в оригинальном 32-бит Wine было 40). Layout-тесты написаны формулами от `size_of::<ptr>()`, хост-независимы, кроме `LOADPARAMS16`/`SEGTABLEENTRY`/`ET_*` (фиксированы).
- Линковка `MODULE_*`/`AccessResource`: тела — батчи module.c/resource.c; extern-сигнатуры здесь не должны дублироваться при склейке.

## Проверка

13 unit-тестов в `src/lib.rs`: layout всех структур (`offset_of!`/`size_of!`, packed-размеры ET_ENTRY/SELFLOADHEADER/LOADPARAMS16/LOADPARAMS), значения `MODULE32_TYPE` и флагов, порядок полей `WINE_MODREF`/`modref_list`, размер union = max(PE/ELF), roundtrip конструирования `WINE_MODREF` с чтением `binfmt.pe`, арифметика макросов NE_* на реальном буфере (включая `szPathName`). PASS 1: файлы только; центральный `cargo test` — за оркестратором.
