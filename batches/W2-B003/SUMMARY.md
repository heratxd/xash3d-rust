# W2-B003 — порт `xash3d/engine/fs_int.h` → Rust

Источник: `/home/heratxd/dev/xash3drust/xash3d/engine/fs_int.h` (141 строка).
Crate: `batches/W2-B003/`, пакет `w2_b003`, edition 2021, **zero deps**,
только `src/lib.rs` + `tests/api.rs`. `cargo test` — **9 passed, 0 failed**.

## API (1-в-1 из заголовка)

- Константы: `FS_API_VERSION = 1`, `FS_API_EXPORT = "FS_GetAPI"`
  (+ добавленная `FS_API_EXPORT_C: &[u8; 10] = b"FS_GetAPI\0"` для FFI/`dlsym` —
  в C такой константы нет, просто удобство).
- Флаги search path (`u32`, как `(1U << n)` в C): `FS_STATIC_PATH`,
  `FS_NOWRITE_PATH`, `FS_GAMEDIR_PATH`, `FS_CUSTOM_PATH`, `FS_GAMERODIR_PATH`
  (опечатка `GAMERODIR` сохранена как в оригинале) и комбинированный
  `FS_GAMEDIRONLY_SEARCH_FLAGS` (= 28).
- Структуры (`#[repr(C)]`):
  - `search_t` { `numfilenames: c_int`, `filenames: *mut *mut c_char`,
    `filenamesbuffer: *mut c_char` } — размер 24, смещения 0/8/16.
  - `searchpath_s` / `searchpath_t` { `filename: [c_char; PATH_MAX]`,
    `pack: *mut pack_s`, `wad: *mut wfile_s`, `flags: c_int`,
    `next: *mut searchpath_s` } — размер 4128 при `PATH_MAX = 4096`.
  - `fs_api_t` — таблица движка: поле `version: c_int` + **21 колбэк**
    (`FS_Open`, `FS_Close`, `FS_Tell`, `FS_Seek`, `FS_Read`, `FS_Write`,
    `FS_VPrintf`, `FS_Getc`, `FS_Eof`, `FS_CreatePath`, `FS_AddGameDirectory`,
    `FS_Search`, `FS_FileSize`, `FS_FileTime`, `FS_GetDiskPath`, `FS_FindFile`,
    `FS_GetSearchPaths`, `FS_AddPack_Fullpath`, `Msg`, `_Mem_Alloc`,
    `_Mem_Free`). Размер таблицы на 64-бит: 176 байт (проверено тестом по полям).
- Экспортируемая функция: `pfnFS_GetAPI = unsafe extern "C" fn(*mut fs_api_t) -> c_int`
  (0 = успех, иначе ошибка).

## Колбэки (fn pointers)

Все поля таблицы — `Option<unsafe extern "C" fn(...)>` (`None` ≡ C `NULL`),
каждому дан именованный тип-алиас `PFN_*` с точной C-сигнатурой
(в т.ч. `FS_CreatePath(char *)` — не-`const`, `Msg` — вариадический `...`).
Общий SAFETY-блок у `fs_api_t` и у типов `PFN_FS_VPrintf`/`PFN_Msg`:
NUL-терминированность строк, живой `file_t` из `FS_Open`, валидность
буферов на `buffersize`/`datasize`, соответствие `va_list`/варагсов формату.
`impl Default for fs_api_t` — пустая таблица (`version = 0`, все `None`).

## Placeholders / dedup-заглушки (помечены `dedup` в коде)

Типы из соседних заголовков, локально продублированные (ABI от них не зависит,
но при интеграции должны стать едиными):

- `qboolean = c_int` — из `common/xash3d_types.h` (C enum / C++ int, ABI — `int`).
- `fs_offset_t = c_long` (`off_t` из `<unistd.h>`, guard `FS_OFFSET_T_DEFINED`).
- `PATH_MAX = 4096` — из `<limits.h>` (значение glibc/Linux).
- `va_list = *mut c_void` — opaque alias: реальное представление платформенно
  (SysV — указатель на `__va_list_tag`, MSVC — `char*`), везде один указатель.
- `file_s`/`file_t`, `pack_s`/`pack_t`, `wfile_s`/`wfile_t` — нулеразмерные
  opaque-структуры: в `fs_int.h` это только forward declaration, полные
  определения живут в `engine/common/filesystem.h`.

## NEEDS (что нужно при интеграции в общий проект)

1. **Dedup**: заменить локальные `qboolean`/`fs_offset_t`/`PATH_MAX`/`va_list`
   и opaque `pack_s`/`wfile_s`/`file_s` едиными определениями проекта
   (полные `pack_t`/`wfile_t` — из `engine/common/filesystem.h`); здесь они
   нужны только как типы указателей, layout на ABI не влияет.
2. **va_list**: реализация `FS_VPrintf`, разбирающая список аргументов,
   обязана использовать платформенное представление `va_list`
   (на Linux x86_64 — `*mut __va_list_tag`), а не `*mut c_void`.
3. **Msg**: определение вариадической C-функции в стабильном Rust невозможно,
   поэтому поле только заполняется со стороны C; из Rust вызывать — `unsafe`
   с точным соответствием формат-строке.
4. **Платформы**: `PATH_MAX` и ширина `off_t`/`c_long` зависят от ОС/ОС-libc;
   layout-тесты в `tests/api.rs` рассчитаны на 64-битный Linux.
5. **Логики нет**: заголовок чисто интерфейсный — ни одного исполняемого
   кода, кроме `Default` для пустой таблицы. Реализации колбэков — не здесь.

## Проверка

- `cargo test`: 9 тестов — значения констант/флагов, размеры и смещения всех
  полей `search_t`/`searchpath_s`/`fs_api_t`, заполнение таблицы фейковыми колбэками
  и реальный вызов `FS_Close`/`FS_Seek` через таблицу, `Default`-состояния,
  размеры opaque-заглушек.
