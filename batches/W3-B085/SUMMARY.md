# W3-B085 — `xash3d/loader/elfdll.c` → Rust (crate `w3_b085`)

## Файлы
- `Cargo.toml` — package `w3_b085`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + `#[cfg(test)]` (18 тестов, 17 прежних + 1 реальный FFI).
- `SUMMARY.md` — этот файл.

Источник: 292 строки, целиком под `#ifdef HAVE_LIBDL`.

## ⚠ Находка (расхождение с брифом)
В файле **нет ELF header/program parsing и нет mmap**: единственное
упоминание дескриптора ELF-библиотеки — закомментированный блок
`dlsym(dlhandle, "<name>_elfdll_image")` (стр. 257–268), PE-обходы
data-directory в `CreateModref` тоже закомментированы (168–192, 200–207).
Поэтому «реальный парсинг на байтовых срезах» здесь — существующая чистая
логика над `char*`: проход по `codec_path` при `dlopen`, `get_sobasename`,
`modname`, линковка хвоста списка modref. Выдуманный ELF-парсер не добавлен.

## API done (публичные items: 9 типов/трейт/alias + 6 const + 8 free fn + 6 inherent-методов + методы трейта `DynLoader`)
- **8 free functions** (C → snake_case, все на `&[u8]`):
  - `elfdll_dlopen(loader, libname, flags, codec_path) -> Option<usize>` —
    прямой `dlopen`, затем сегменты `codec_path` по `':'` (цикл пока остаток
    непуст, пустой сегмент → кандидат == `libname`, хвостовой `':'` кончает
    проход); кандидат `seg/libname`; порог `seg.len()+namelen+1 >= 256` →
    отказ без попытки и без дальнейших сегментов (граница покрыта тестом).
  - `get_sobasename_bytes(path) -> Vec<u8>` / `get_sobasename(&str) -> String` —
    basename по последнему `'/'` (с поиском `'\\'` только после него), иначе
    по последнему `'\\'`; отрезка расширения по последнему `'.'` (ведущая
    точка → пусто); ASCII-`tolower`.
  - `modname_of(filename) -> &[u8]` — только после последнего `'\\'`
    (`'/'` не режет — квирк C сохранён).
  - `create_modref(registry, hmodule, path) -> usize` — `WineModref::new` +
    линковка в хвост реестра (prev/next/tail как в C, стр. 212–225).
  - `elfdll_load_library_ex_a(loader, registry, codec_path, path, _flags,
    last_error) -> Option<usize>` — `soname = sobasename + ".so"`,
    `RTLD_LAZY`; провал → `*last_error = ERROR_FILE_NOT_FOUND`, `None`;
    `flags` не используется, как в C.
  - `elfdll_unload_library(Option<&WineModref>)` — пустое тело, как в C.
  - `rva(base, va) -> u32` — макрос `RVA` с 32-битным усечением/wrap
    (только для закомментированного кода в оригинале).
- **Типы** (все помечены `dedup` в коде): `HModule=usize` (windef.h),
  `Module32Type::{Pe=1,Elf=2,ElfDll=3}` (module.h), `DynLoader` (трейт,
  `dlfcn.h`; REALIZATION: дефолты на Unix — реальные `dl*`, вне Unix —
  нейтральные, + дефолтный `dlsym`), `LinuxDynLoader` (конкретный
  FFI-лоадер, REALIZATION), `TodoDynLoader` (`pub type` alias на
  `LinuxDynLoader`, прежнее имя стаба), `ElfdllImage` (стр. 38–42, только
  тип — логики с ним в активном коде нет), `WineModref` (module.h, только
  записываемые этим файлом поля + обнулённые счётчики), `ModrefNode`
  (module.h `modref_list`, prev/next — индексы вместо указателей),
  `ModrefRegistry` (глобал `local_wm` из loader.h/module.c).
- **6 const**: `RTLD_LAZY=1`, `RTLD_NOW=2`, `ERROR_FILE_NOT_FOUND=2`,
  `ERROR_OUTOFMEMORY=14`, `DLOPEN_BUFFER_SIZE=256`, `SOBASENAME_BUFFER_SIZE=129`
  (последняя — только память о размере; в C `strcpy/strcat` не проверяются).
- **6 методов**: `WineModref::{new,new_str}`, `ModrefRegistry::{new,len,is_empty,link}`.

## Stub (не реализовано, только `todo!()`/замена)
- `DynLoader::dlopen` / `dlclose` / `dlerror` (`dlfcn.h`) — РЕАЛИЗОВАНЫ
  (REALIZATION ниже): `LinuxDynLoader` на FFI к libdl + нейтральные
  дефолты трейта вне Unix; логика поверх трейта по-прежнему покрыта
  фейковым loader'ом в тестах.
- `GetProcessHeap` + `HeapAlloc(HEAP_ZERO_MEMORY)` — заменены владением
  (`WineModref::new`); ветка отказа `CreateModref` (`NULL` → `dlclose` +
  `ERROR_OUTOFMEMORY` в `LoadLibraryExA`) в Rust недостижима.
- `SetLastError` — out-параметр `last_error: &mut u32`; `TRACE/ERR/WARN`
  (включая текст `dlerror()`) — отброшены (вызов `dlerror()` при провале
  сохранён ради паритета, результат не пишется).
- `codec_path` — параметр-вызывающий (в C глобал из `win32.c`), источник не портирован.

## Отклонения от C (безопасность, не семантика для валидных входов)
- `modname` — владеющая копия суффикса вместо указателя внутрь `filename`.
- Хэндл хранится полным `usize` (в C каст `(int)dlhandle` режет 64 бита).
- Имя/`soname` не урезаются до 129 байт (в C переполнение буферов — UB).
- `get_sobasename(&str)` на невалидном UTF-8 даёт `U+FFFD`; байтовая версия точна.

## NEEDS
1. ~~Реальный `DynLoader` на FFI к libdl~~ — сделано (REALIZATION ниже).
   Осталось: решить судьбу закомментированного
   `dlsym("<name>_elfdll_image")` + `ERROR_BAD_FORMAT` (сейчас только тип;
   метод `DynLoader::dlsym` для этого теперь есть).
2. Интеграция с module.c: `ModrefRegistry` ↔ глобал `local_wm` списка,
   `MODULE_FindModule`/структура `WINE_MODREF` целиком (здесь только поля
   этого файла), `short_filename/modname` (в C закомментированы).
3. Источник `codec_path` (парсинг `wine.conf`/`EXTRA_LD_LIBRARY_PATH` —
   в `win32.c`, не в этом файле) и логирование `TRACE/ERR/WARN`.
4. `HAVE_LIBDL`-гейт не моделируется (крейт всегда «libdl-версия», как в др. пакетах).

## Проверка
PASS 1: только запись файлов, `cargo test` не запускался (центральный тест —
у оркестратора). Синтаксис сверен через `rustfmt --check` (parse OK, есть
форматирующие diffs). Тесты (17): sobasename ×4, modname, rva, dlopen ×6
(прямой хит, fallback-порядок, пустые сегменты/хвостовой `:`, граница
overflow 255/256, overflow после/до успеха), create+линковка, load ×2
(успех через codec_path, провал → FILE_NOT_FOUND), unload-noop, dedup-значения.

## REALIZATION (Linux DynLoader, W3-B085)

До: `TodoDynLoader` — 3× `todo!()` (`dlopen`/`dlclose`/`dlerror`),
`DynLoader` без дефолтов; baseline 17 passed.
После (только `src/lib.rs`, ноль новых зависимостей, API/тесты сохранены):

- **Конкретный `LinuxDynLoader`** — реальный FFI через самодостаточный
  модуль `native_dl` (паттерн W3-B081/W2-B049/W2-B050):
  `#[cfg_attr(target_os = "linux", link(name = "dl"))] extern "C" { dlopen / dlsym / dlclose / dlerror }`.
  `dlopen`: `CString::new(name)` (внутренний NUL → `None` без вызова),
  NULL → `None`, иначе хэндл `usize`; `flags` как есть (`RTLD_LAZY` и т.д.
  пробрасывает вызывающий, как в C). `dlsym`: 0-хэндл → `None`,
  pending-ошибка сбрасывается `dlerror()` перед вызовом, NULL → `None`.
  `dlclose`: 0-хэндл игнорируется. `dlerror`: NULL → `""`, иначе копия
  строки (`CStr`, lossy). Пустое имя уходит в `dlopen("")` как есть
  (glibc: хэндл главной программы — проверено тестом).
- **Трейт `DynLoader`**: все методы получили дефолты — на Unix делегируют
  в тот же `native_dl`, на не-Unix нейтральные (NULL/`None`, пустая
  строка, no-op). Добавлен дефолтный `dlsym(&self, handle, symbol)`
  (существующие impl'ы не ломает; нужен будущему
  `dlsym("<name>_elfdll_image")`). `LinuxDynLoader`: явный impl на Unix,
  пустой impl (дефолты) вне Unix. `TodoDynLoader` сохранён как
  `pub type TodoDynLoader = LinuxDynLoader` (прежнее имя, больше не стаб).
- `todo!()` в `src/lib.rs` не осталось (`grep -n 'todo!'` пуст).

Тесты: 17 прежних без изменений + новый
`linux_dyn_loader_real_dlopen_dlsym_dlclose_dlerror` (`#[cfg(unix)]`):
отсутствующая библиотека → `None` + непустой `dlerror()`; внутренний NUL
→ `None`; `dlopen("")` → хэндл главной программы; `libc.so.6` грузится,
`dlsym("strlen")` резолвится, отсутствующий символ/`dlsym(0)` → `None`;
`dlclose` хэндла и 0 без паники; alias `TodoDynLoader` работает.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b085 cargo test` —
GREEN, 18 passed / 0 failed, без warning'ов. Изменены только
`src/lib.rs` и этот `SUMMARY.md`; локального `target/` в крейте нет.
