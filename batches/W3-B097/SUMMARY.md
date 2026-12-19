# W3-B097 — win32.c (6633) + win32.h (34) → Rust

Пакет `w3_b097`, edition 2021, ZERO deps. Файлы: `Cargo.toml`, `src/lib.rs` (7942 стр.),
`src/export_tables.rs` (сгенерирован из C `exp_*` массивов), `src/gl_tables.rs` (471 GL-имя).
Локально прогнан `cargo test`: **23 passed** (18 baseline + 5 новых `linux_platform_*`; см. REALIZATION и «Проверка»).

## Что в цифрах

- Экспорт-таблицы: **411 записей** в 21 библиотеке (kernel32 168, msvcrt 97, user32 45,
  gdi32 14, advapi32 10, winmm 10, ole32 9, msdmo 7, msvcr100 6, oleaut32 4, crtdll/comctl32/wsock32/shlwapi/sdl2 по 2-3, psapi/version/opengl32/comdlg32/ddraw* по 1, msvcr80 23, msvcp60 2, pncrt 15 — см. таблицы).
  Виды: Emulated 383, Native 24, Undefined 4 (Fls*). Уникальных `EmulatedFn` вариантов — **359**.
- GL-таблица `glfunctions[]`: **471** записей (GLFF-имена; врапперы expgl* не генерируются, см. NEEDS).
- `Win32Platform` trait: **87 методов**; после REALIZATION дефолты — реальные тела где возможно и нейтральные no-op/Err-значения где нет (было 87 макросов-заглушек, стало 0; ни один дефолт не паникует), плюс конкретный `LinuxPlatform`.
- `Win32Emulator`: **407 pub-методов** (включая exp_/plain алиасы и slice-твины).
- Типы из win32.h/com.h/wine: GUID, DRVR/PDRVR, tls_s, IUnknown/IClassFactory vt, SYSTEM_INFO (union),
  OSVERSIONINFOA/W, STARTUPINFOA, SYSTEMTIME/FILETIME, RECT/POINT, CRITICAL_SECTION, MEMORYSTATUS,
  TIMECAPS, TIME_ZONE_INFORMATION, WIN32_FIND_DATAA, MONITORINFO(Ex), LOGPALETTE, MY_MEDIA_TYPE (packed),
  AllocHeader, CritSect, ThList, MutexList + константы/хэндлы модулей (0x120…0x130).

## API по группам функций (статус: REAL / FAKE-C / PLATFORM / TABLE)

| Группа (C) | Статус | Что сделано |
|---|---|---|
| Аллокатор mreq_private/my_release/my_mreq/my_size/my_realloc + GC | **REAL** | header prev/next, magic 0xdeadbeef, type-dispatch (event unlink, cond/mutex destroy, critsect slots), unlink, garbage_collection |
| Heap/Local/Global (округление 0xfff, double-free hack, GlobalSize=100000) | **REAL** | включая faithful баги C |
| События/Семафоры/Мьютексы/Wait* (mutex_list, type 0/1/2) | **REAL логика, pthread в LinuxPlatform** | duplicate-by-name, решения wait по duration 0/-1/>0, auto-reset, release-сигналы; pthread — через trait, `LinuxPlatform` исполняет реальные pthread mutex/cond |
| CriticalSection (CRITSECT в 1-м слоте) | **REAL счётчик + pthread lock/cond** | enter/leave/delete, recursive owner check |
| TLS unix-список + QTX map[64] | **REAL** | обе ветки C (qt_mode), QTX без FS-сегмента — массив значений |
| CreateThread/Resume/Exit + th_list | **REAL список, REAL pthread/std::thread в LinuxPlatform** | WaitForSingleObject по thread-хэндлу join-ит |
| kernel32 прочие (version, systeminfo, tick, perf, drive, temp, dirs, file IO, affinity) | **REAL/FAKE-C, PLATFORM-хост REAL в LinuxPlatform** | GetTickCount всегда 0 (faithful tcstart-баг), GetSystemDirectoryA ничего не пишет, GetVersion=0xC0000004, VersionEx 5.1/SP2, metrics 800x600, TZ Central; CreateFile/Read/Write/Seek/Find*/Mapping/Resources/Virtual — реальные std::fs/mmap тела в `LinuxPlatform` |
| advapi32 Reg* (10) | **REAL в LinuxPlatform (fs-реестр)** | методы-обёртки есть; RegQueryInfoKeyA — REAL no-op ERROR_SUCCESS как в C; профиль INI (IniFileMapping ключ) REAL поверх registry (тест на LinuxPlatform) |
| user32 (45) | **FAKE-C REAL** | фейковый экран 800x600, GetDC=1, MessageBox IDOK/IDIGNORE(QTX), EnumWindows колбэки, cursor/show_cursor счётчики; LoadStringA — шов (neutral, см. REALIZATION) |
| gdi32 (14) | **FAKE-C REAL** | CreateFont=0, DrawText=8, DeleteDC(0x81), GetDeviceCaps QTX 24/1, CreateDIBSection статический буфер, CreatePalette копирует |
| ole32/oleaut32 (9+4) | **REAL** | COM-реестр register/unregister (faithful shift-алгоритм), CoCreateInstance (REGDB_E_CLASSNOTREG), CoTaskMem→my_mreq, StringFromGUID2 формат+snprintf-семантика, SysAllocStringLen BSTR-префикс, SysStringByteLen narrow-strlen баг |
| msdmo MediaType (7) | **REAL** | init/copy/create/duplicate/free/delete поверх my_mreq |
| winmm/psapi/version (10/1/1) | **REAL/FAKE-C** | timeGetDevCaps 1..65535, joy/wave = 0, OpenDriver = -1, GetModuleBaseNameA = 0 (#if 0 в C), GetFileVersionInfoSizeA = 0 |
| msvcrt/crtdll/pncrt/msvcr80/msvcr100/msvcp60 (97+…) | **REAL** | malloc/free/calloc/realloc/new/delete через my_mreq; строки (strcmp/strchr/strrchr/strdup/wcscpy…), atoi/atof, ctype ASCII, mem*, math (log10/pow/trig/fmod/floor/ldexp/frexp/ftol trunc), _initterm реальный обход, _initterm_e no-op, _time64=0; fopen/fclose/fwrite/mkdir/getenv/errno/clock/rand/time/strtol — REAL тела (generic-дефолты + `LinuxPlatform` std::fs); WRFF-подмножество (strncat/strspn/strpbrk/strerror/isupper/puts/ctime) — REAL generic passthrough, fgets/feof — REAL stateful в `LinuxPlatform`; printf/scanf — шов (нет varargs в сигнатуре, см. REALIZATION) |
| wsock32 htonl/ntohl | **REAL** | from_be/to_be |
| shlwapi PathFind* + _splitpath/_mbsupr | **REAL** | включая баг PathFindFileNameA (указатель на '\\') |
| comctl32 (3) | **REAL/FAKE-C** | StringFromGUID2, InitCommonControls no-op, CreateUpDownControl=0 |
| comdlg32 GetOpenFileNameA, ddraw DirectDrawCreate | **REAL (константы)** | 1 и 0; ddraw в C не входит в libraries[] — таблицы под неё нет, метод есть |
| sdl2 (3) | **FAKE-C REAL, mouse-state — шов** | NumJoysticks/GameControllerGetAxis=0; GetRelativeMouseState — neutral (0,0), SDL-бэкенда в порте нет |
| opengl32 wglGetProcAddress | **REAL поиск, REAL резолв в LinuxPlatform** | 471-имённая таблица, case-insensitive, null при miss; резолв — dlsym(RTLD_DEFAULT/libGL), враппер — нейтральный трамплин |
| LookupExternal/ByName + add_stub + stubprint | **REAL логика, REAL thunk-арена в LinuxPlatform** | поиск по имени (case-sensitive как strcmp)/ординалу, Undefined=-1, miss→native try→stub; label trunc 31, MAX 1024, thunk-шаблон x86 24 байта константой, арена mmap RWX с патчем target/index |
| Интерлоки | **REAL** | atomic xadd/cmpxchg/inc/dec на raw ptr |
| MultiByte↔WideChar, lstr* | **REAL с оговоркой** | цикл expMultiByteToWideChar 1:1 (siz1=-1 ничего не пишет); WideCharToMultiByte — narrowing low-byte вместо Wine CP-конверсии |
| _setjmp3, _EH_prolog | **ШОВ (neutral)** | x86 asm в C не портирован; платформа возвращает 0/no-op без паники |
| LoadLibraryA/GetProcAddress/GetModuleHandle* | **REAL диспетчер, REAL native в LinuxPlatform (dlopen)** | нормализация имени (last '\\', c:\windows\, .\), fake-хэндлы 0x120…, GetModuleHandle(NULL)→fake PE header (упрощённый), QTX-гейты wininet/ddraw/advapi32; native-путь — dlopen/dlsym/dlclose + /proc/self/maps |

## REALIZATION (W3-B097)

До этого пасса: фактический grep по `src/lib.rs` давал **87** макросов-заглушек в дефолтах
`Win32Platform` (90 строк grep с учётом 3 упоминаний в комментариях — прежняя цифра «3» была неверна).
После: **0** в `src/`. Ни один дефолт трейта не паникует: где нет generic-тела — нейтральный
no-op/Err-стиль результат (null/-1/0/ERROR_FILE_NOT_FOUND и т.п., зеркаля C-семантику отказов).
Поверх дефолтов добавлен конкретный хост-бэкенд **`LinuxPlatform`** (`LinuxPlatform::new()` —
реестр под `$XDG_DATA_HOME/w3-b097/registry` или `~/.local/share/w3-b097/registry`,
`with_registry_root(path)` — явный корень). По группам трейта:

- **(1) Память (alloc/free/mem_lock/list_lock/free_registry).** Дефолт REAL: size-prefix
  `Layout`-аллокатор (16-align, размер в префиксе — пара alloc/free без внешней таблицы);
  `mem_lock/list_lock` — REAL pthread static-mutex на unix (no-op на прочих ОС).
  `LinuxPlatform` наследует пару alloc/free и локи; `free_registry` в нём очищает только
  хэндлы реестра (данные на диске персистентны), в дефолте — no-op.
- **(2) Синхронизация/потоки.** Дефолты mutex/cond — REAL pthread-вызовы на unix
  (контракт: эмулятор всегда выделяет под pm/pc 64 байта). `cond_timedwait`: дефолт —
  немедленный ETIMEDOUT(110), в `LinuxPlatform` — настоящий `pthread_cond_timedwait`.
  Потоки в `LinuxPlatform`: `std::thread::spawn` с guest-proc (transmute указателя),
  `JoinHandle`-карта для join, `pthread_self`, `pthread_exit`; дефолты — neutral
  create=0/join=false, exit_* — `process::exit/abort`. Оговорка: бесконечное ожидание события
  через `Win32Emulator` (&mut-монополия одного эмулятора) по-прежнему упирается в модель
  порта; сам платформенный sync-примитив реален и проверен прямыми вызовами + timed-wait.
- **(3) Время/счётчики.** REAL везде: `now_unix` — `SystemTime`, `local_tm/gmt_tm` —
  `localtime_r/gmtime_r` (fallback — чистый UTC civil-from-days), `performance_counter` —
  монотонный `Instant`, `page_size` — `sysconf(_SC_PAGESIZE)`, sleep — `thread::sleep`,
  `/proc/cpuinfo` и `/proc/meminfo` читаются `std::fs`. `rand/srand` — REAL MSVC LCG
  (дефолт: static atomic; `LinuxPlatform`: per-instance состояние).
- **(4) Модули/native/GL/stubs.** `LinuxPlatform` REAL: `find_module/module_filename` —
  парсинг `/proc/self/maps` (+`dlinfo(RTLD_DI_LINKMAP)` для dlopen-хэндлов);
  `load_library_native` — `dlopen` с вариантами имени (`libX.so`, `X.so`, `libX.so.1`,
  RTLD_NOW→RTLD_LAZY) и кэшем хэндлов; `free_library_native` — `dlclose` только кэшированных
  хэндлов (чужие/фейковые указатели не трогаем); `get_proc_address_native`/`native_lookup_name` —
  `dlsym`; `gl_get_proc_address` — `dlsym(RTLD_DEFAULT)` затем `libGL.so.1`.
  `emulated_function_address/gl_wrapper_address/stub_fallback` — адреса реальных вызываемых
  трамплинов (extern fn, возвращают 0; fallback печатает как C). `stub_thunk_alloc` в
  `LinuxPlatform` — REAL mmap RWX-арена 1024×24, копия C-шаблона, патч target/index по C-константам.
  ШВЫ: `native_lookup_ordinal` — null (у ELF нет ординалов; PE-fallback для настоящих Windows DLL
  не портирован); GL-врапперы `expgl*` телами не генерируются (трамплин return 0);
  32-бит thunk на x86_64-хосте не исполняется (арена/патч реальны, исполнение — нет).
- **(5) Реестр.** `LinuxPlatform` REAL на std::fs: hive = подкаталог корня
  (`HKLM/HKCU/HKCR/HKU/HKCC`), ключи = вложенные подкаталоги (компоненты percent-encoded,
  `..` экранируется), значения = файлы `v_<encoded>.bin` (u32 LE type + сырые данные).
  Реализованы open/create (status 1=created/2=existing)/query (MORE_DATA при малом буфере,
  count=required)/set/enum_value/enum_key/close для predefined-hive и открытых хэндлов;
  профиль INI поверх него работает и проверен тестом. Дефолты трейта — пустой реестр
  (open/create/query/set → ERROR_FILE_NOT_FOUND, enum → ERROR_NO_MORE_ITEMS, close → 87).
- **(6) Файлы/каталоги/find.** `LinuxPlatform` REAL на std::fs: open по unix-флагам
  (O_ACCMODE/CREAT/TRUNC/APPEND), read/write/seek, stdio fd 0/1/2 сохраняют C-смысл,
  close_fd, mkdir, `find_first/next/close` через readdir + wildcard (`*`/`?`, case-insensitive,
  сортировка по имени, заполнение `WIN32_FIND_DATAA`), `mkstemp_raw` через `create_new`-цикл
  по маске `XXXXXX`. Хэндлы — синтетические id ≥0x10000 (HANDLE = id as ptr, как и в C-модели
  fd-as-handle). Дефолты — C-отказы (-1 / INVALID_HANDLE_VALUE).
- **(7) Mapping/ресурсы/Virtual.** `LinuxPlatform` REAL на mmap: `VirtualAlloc/Free`
  (MEM_RELEASE берёт размер из трекинга), `Create/OpenFileMapping` — anonymous shared
  mmap по имени (при max=0 размер подхватывается из открытого файла). Ресурсы REAL файловые:
  `find_resource` читает файл с именем ресурса, `load/lock/size/free` — по id в карте.
  ШОВ: `load_string` — neutral (пишет NUL, возвращает 0): в trait нет источника строковой таблицы.
- **(8) CRT.** REAL: `strtol` (базы 0/2..36, насыщение), `getenv` (дефолт — leak-CString;
  `LinuxPlatform` — кэш CString на инстанс, изменения env после первого чтения не видны),
  `errno` — `last_os_error`, `clock` — libc `clock()`, `fopen/fclose/fwrite/mkdir` — std::fs
  в `LinuxPlatform` (FILE* = адрес Box-состояния), `fgets/feof` — stateful по нему же (eof-флаг),
  `crt_passthrough` — REAL подмножество (strncat/strspn/strpbrk/strerror/isupper/puts/ctime).
  ШВЫ: `format_variadic` — REAL только литерально (`%%`→`%`, остальное как есть): сохранённая
  сигнатура не несёт varargs, подстановка `%d/%s` невозможна без смены API; `scan_variadic` —
  neutral 0 по той же причине; `setjmp3_raw` — 0, `eh_prolog_raw` — no-op (x86 asm не портирован).
- **(9) SDL.** ШОВ: `sdl_relative_mouse_state` — neutral (0,0); SDL-бэкенда в порте нет.

## Отклонения (намеренные, задокументированы в коде)

- CreateEvent/Mutex/Semaphore duplicate-name: C early-return отдаёт pp->pm, мы — entry-хэндл (иначе Wait кастует объект в mutex_list и ломается).
- expQueryPerformanceCounter пишет значение платформы (в C вызов longcount закомментирован, функция возвращает 1 и не пишет).
- WaitForMultipleObjects+WaitAll: NULL как в C (WaitAll не поддержан); WaitForMultipleObjects с WaitAll обходит все.
- GetVersionExW: C зовёт Wine MultiByteToWideChar(-1); мы пишем явно, т.к. expMultiByteToWideChar с siz1=-1 бугнут.
- mutex_list/th_list/critsecs хранятся Vec/Box вместо raw linked list (хэндлы стабильны через Box).
- Таблицы: #ifdef-ветки (QTX и пр.) включены безусловно; qt_mode гейтит только поведение методов.

## NEEDS (осталось после REALIZATION)

1. **Variadic**: wsprintf/sprintf/_snprintf/sscanf/printf/fprintf — нужна сигнатура с аргументами
   (C va_list в сохранённом API трейта отсутствует); сейчас форматтер литеральный, scanf — neutral 0.
2. **x86 asm**: _EH_prolog, _setjmp3 (neutral 0/no-op); исполнение 32-бит stub-thunk на x86_64-хосте.
3. **Native PE**: PE_FindExportedFunction-fallback для настоящих Windows DLL и ordinal-lookup
   (ELF dlopen-путь в `LinuxPlatform` реален, PE-пути нет); GL-врапперы expgl* телами не генерируются.
4. **LoadStringA**: нет источника строковой таблицы в trait (neutral NUL/0); SDL relative mouse — neutral (0,0).
5. **PF-детект**: парсинг /proc/cpuinfo флагов (fdiv_bug и т.п.) в GetSystemInfo — сейчас PF остаётся нулями.
6. **WideChar CP-конверсия**: заменить narrowing на настоящую CP65001/ACP конвертацию.
7. Мелочи: CRITSECS_NEWTYPE ветка (не собрана в C), CONFIG_QTX_CODECS GetThreadPriority/FindNextFile через readdir, LoadLibraryExA/WRFF native-указатели (strstr/qsort/ceil/…) резолвятся только через platform native lookup; кэш getenv в `LinuxPlatform` не видит поздних мутаций env.

## Проверка

`cargo test` локально: **23 passed, 0 failed** — 18 baseline (mock-platform в #[cfg(test)] покрывает аллокатор/GC,
критические секции, TLS обе ветки, события/семафоры/мьютексы, COM, lookup/stub, профиль, media-type/BSTR,
CRT-строки/interlocked, версии/память; чистые хелперы — muldiv, GUID, пути, meminfo, multibyte-циклы)
плюс 5 новых `linux_platform_*`: время/rand/strtol/env/format, файлы+find+fopen+fgets+mkstemp,
fs-реестр+персистентность+профиль через эмулятор, pthread-sync/thread-join/VirtualAlloc/mapping/ресурсы/
stub-арена/модули(dlopen+dlsym), интеграция эмулятора поверх LinuxPlatform (critsec/event/timed-wait/thread/memstatus).

## FIX PASS (report5: 22 passed / 1 failed)

- Падение: `linux_platform_emulator_integration` — `attempt to subtract with overflow` в
  `finalize_memory_status` (бывш. `src/lib.rs:3361:29`).
- Root cause: код считал `TotalPhysical`/`AvailPhysical` в u64 и вычитал без защиты. Поля
  MEMORYSTATUS — u32 и на хостах >4GiB уже усечены (`as u32` в `memory_status_from_meminfo`,
  как DWORD в C), поэтому avail-сумма может превысить total-сумму даже при avail < total в kB;
  в debug это паника overflow, в C — wrap. Локально на текущем meminfo тест проходил, поэтому
  добавлен детерминированный регрессионный кейс в существующий `meminfo_parse`
  (avail > total; wrap самих сумм; `dwTotalPhys==0`).
- Фикс (код, не тест — тест C не противоречил): `finalize_memory_status` переведён на C-семантику
  `expGlobalMemoryStatus` (win32.c:4844-4849): u32 wrapping-сложения/вычитание, load считается
  только при `dwTotalPhys != 0` (иначе не трогается, как в C); guard `TotalPhysical >= 100`
  сохранён вместо C-овского SIGFPE при делении на 0. Тест только усилен кейсами выше.
- Проверка (`CARGO_TARGET_DIR=/tmp/opencode/fix-w3b097 cargo test`): lib —
  `test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s`;
  doc-tests — `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`.
  Итого: **23 passed, 0 failed** (было 22 passed / 1 failed); `target/` и `Cargo.lock` в батче удалены.

## REALIZATION CLEANUP (W3-B097, verification pass)

Конкурентный писатель дождался, не перетирая: на момент взятия `src/lib.rs` не менялся
с 19:11:22, этот файл — с 19:11:40 (проверено; повторная проверка перед правкой — без изменений).
Работа `LinuxPlatform` и секции REALIZATION/FIX PASS выше сохранена как есть; этот пасс
только перепроверил диск, прогнал тесты своим таргетом и зафиксировал счётчики.

Before/after (verbatim):

- BEFORE (снапшот до перезаписи, файлы от 12.12): `grep -rn 'todo!()' src/*.rs` →
  **3** (все три — doc-комментарии `lib.rs:11,666,681`, тел нет);
  `grep -rn 'todo!' src/*.rs` → **90**; `grep -rn 'unimplemented!' src/*.rs` → **0**.
  Итого реальных тел-заглушек: **87** (все дефолты `Win32Platform`, старый `lib.rs:690-1024`)
  плюс 3 doc-упоминания = 90 строк.
- AFTER: `grep -rn 'todo!()' src/*.rs` → **0**; `grep -rn 'todo!' src/*.rs` → **0**;
  `grep -rn 'unimplemented!' src/*.rs` → **0**. Shutdown-методы `-> !` дефолтами не паникуют:
  `process::exit/abort` (Linux-вариант `exit_thread` — `pthread_exit`).

Disposition по 87 методам трейта (дефолт / `LinuxPlatform`):

- (1) Память, 7: `alloc_mem/free_mem` — REAL size-prefix Layout-пара (16-align);
  `mem_lock/mem_unlock/list_lock/list_unlock` — REAL pthread static-mutex (unix);
  `free_registry` — дефолт no-op, Linux чистит хэндлы реестра.
- (2) Sync/потоки, 16: mutex/cond init/destroy/lock/unlock/wait/signal — REAL pthread
  (контракт 64 байт под pm/pc); `cond_timedwait` — дефолт немедленный ETIMEDOUT=110,
  Linux — настоящий `pthread_cond_timedwait`; `create_thread` — дефолт 0, Linux —
  `std::thread::spawn`+JoinHandle-карта; `join_thread` — дефолт false, Linux join;
  `thread_self_id` — `pthread_self`, `process_id` — `std::process::id`;
  `exit_thread/exit_process/abort_process` — `pthread_exit`/`process::exit`/`abort`.
- (3) Время, 11: все REAL — `SystemTime`, `localtime_r/gmtime_r` (+civil fallback),
  монотонный `Instant`, `sysconf(_SC_PAGESIZE)`, MSVC LCG rand/srand,
  `std::fs::read_to_string("/proc/cpuinfo"|"/proc/meminfo")`, `thread::sleep`.
- (4) Модули/GL/stubs, 12: `find_module/module_filename/load_library_native/
  free_library_native/get_proc_address_native/native_lookup_name/gl_get_proc_address` —
  Linux REAL (`/proc/self/maps`, `dlopen/dlsym/dlclose` RTLD_DEFAULT/libGL), дефолты null/0/None;
  `emulated_function_address/gl_wrapper_address/stub_fallback_address` — адрес реального
  вызываемого трамплина return 0; `stub_thunk_alloc` — Linux REAL mmap RWX-арена×1024 с патчем
  C-шаблона (исполнение 32-бит thunk на x86_64-хосте — шов), дефолт — трамплин;
  `native_lookup_ordinal` — neutral null (ordinal у ELF нет, PE-fallback не портирован).
- (5) Реестр, 7: Linux REAL fs-реестр (hive=подкаталог, `v_<encoded>.bin` со u32-префиксом типа;
  open/create/query/set/enum_value/enum_key/close, MORE_DATA/NO_MORE_ITEMS по Win32);
  дефолты — пустой реестр: open/create/query/set → ERROR_FILE_NOT_FOUND(2), close →
  ERROR_INVALID_PARAMETER(87), enum → ERROR_NO_MORE_ITEMS(259).
- (6) Файлы, 10: Linux REAL std::fs/readdir+wildcard (open/read/write/seek/close_fd/mkdir/
  find_first/find_next/find_close/mkstemp); дефолты — C-отказы -1/INVALID_HANDLE_VALUE/0.
- (7) Mapping/ресурсы/Virtual/строки, 10: Linux REAL mmap (`VirtualAlloc/Free`,
  `Create/OpenFileMapping`, ресурсы `find/load/lock/free/sizeof` по файлу ресурса с именем);
  дефолты null/0; `load_string` — neutral шов в обоих (NUL+0: источника строковой таблицы нет).
- (8) CRT, 13: `strtol_raw` REAL (базы 0/2..36, насыщение); `getenv_raw` REAL `std::env`
  (дефолт leak-CString, Linux — кэш на инстанс), `errno_raw` REAL `last_os_error`,
  `clock_raw` REAL libc `clock()`; `fopen/fclose/fwrite/mkdir` — Linux REAL std::fs,
  дефолты null/-1/0; `crt_passthrough` REAL подмножество (strncat/strspn/strpbrk/strerror/
  isupper/puts/ctime generic + файловый fgets/feof в Linux); `format_variadic` — REAL только
  литерально (`%%`→`%`): сигнатура без varargs не несёт аргументов — шов;
  `scan_variadic` — neutral 0 по той же причине; `setjmp3_raw` — neutral 0, `eh_prolog_raw` —
  neutral no-op (x86 asm не портирован).
- (9) SDL, 1: `sdl_relative_mouse_state` — neutral (0,0), SDL-бэкенда в порте нет.

Проверка этого пасса: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b097c cargo test` →
lib `test result: ok. 23 passed; 0 failed; 0 ignored` (18 baseline + 5 `linux_platform_*`),
doc-tests `0 passed; 0 failed`; 5 warning — только стиль пресуществующих алиасов типов.
Публичный API и тесты не менялись. В батче `target/` отсутствует (тест гонялся во внешний
target-dir); `Cargo.lock` (151 байт, существовал до пасса — 12.12) оставлен как есть.
