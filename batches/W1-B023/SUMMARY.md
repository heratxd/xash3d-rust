# W1-B023 — `xash3d/common/port.h` (198 строк) → Rust (crate `w1_b023`)

## Файлы
- `Cargo.toml` — package `w1_b023`, edition 2021, **ноль зависимостей**.
- `src/lib.rs` — порт (только Linux/x86_64-ветка оригинала).
- `tests/api.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

Трогалась только `batches/W1-B023/`. Целевая платформа — **Linux**;
Windows-ветки пропущены (ниже). `#![forbid(unsafe_code)]`.

## API (портировано)

### Константы: 14 `pub const`
| Rust | C-оригинал | Значение (Linux/x86_64) |
|---|---|---|
| `XASH_64BIT: bool` | `#define XASH_64BIT` при `__LP64__`/`__x86_64__`/… | `cfg!(target_pointer_width="64")` → `true` |
| `ARCH_SUFFIX: &str` | `"64"` если `XASH_64BIT`, иначе пусто | `"64"` |
| `XASH_MOBILE_PLATFORM: bool` | Android/iOS/Sailfish | `false` на Linux |
| `PATH_SPLITTER: &str` | non-Windows ветка | `"/"` |
| `OS_LIB_EXT: &str` | Linux (ELF-`else`) | `"so"` |
| `OPEN_COMMAND: &str` | Linux-`else` | `"xdg-open"` |
| `MENUDLL: &str` | `"libxashmenu" ARCH_SUFFIX "." OS_LIB_EXT` | `"libxashmenu64.so"` |
| `CLIENTDLL: &str` | `"client" ARCH_SUFFIX "." OS_LIB_EXT` | `"client64.so"` |
| `VGUI_SUPPORT_DLL: &str` | `"libvgui_support." OS_LIB_EXT` | `"libvgui_support.so"` |
| `O_BINARY: i32`, `O_TEXT: i32` | обе `0` (Windows-расширения, на не-Windows 0) | `0`, `0` |
| `MKDIR_MODE: u32` | режим из макроса `_mkdir`: `S_IRWXU\|S_IRWXG\|S_IROTH\|S_IXOTH` | `0o775` |
| `INT_MAX: i32` | fallback `#ifndef INT_MAX` | `i32::MAX` (2147483647) |
| `USHRT_MAX: u16` | fallback `#ifndef USHRT_MAX` | `u16::MAX` (65535) |

### Типы: 11 алиасов + 1 структура (3 имени)
Не-Windows typedef'ы (строки 117–134 оригинала), как type aliases на `core`:
- `BYTE = u8`, `WORD = i16` (**знаковый** `short int` в оригинале!), `DWORD = u32`,
  `LONG = i32`, `ULONG = u32` (LP64: `unsigned int` = 32 бита), `WPARAM = i32` (знаковый), `LPARAM = u32`;
- `HANDLE = HMODULE = HINSTANCE = *mut core::ffi::c_void`, `LPSTR = *mut core::ffi::c_char`;
- `Point { x: i32, y: i32 }` (`#[repr(C)]`, `POINT`/`tagPOINT` — алиасы на неё; поля со сдвигом 0/4, размер 8).

`size_t`/`ssize_t` в оригинале **не объявляются** — это `usize`/`isize` из `core`, алиасы не нужны и не выдуманы.

### Функции: 2 `#[inline] fn`
- `max<T: PartialOrd>(a, b) -> T`, `min<T: PartialOrd>(a, b) -> T` — из макросов
  `max(a,b)`/`min(a,b)`. В Rust аргументы вычисляются один раз (в C-макросе — дважды).

### Чего в оригинале нет (не портировано, потому что отсутствует)
- **`likely`/`unlikely`** — в `port.h` нет `__builtin_expect` и самих макросов; портировать нечего.
- **Alignment-атрибуты** (`alignas`, `__attribute__((aligned))`) — в файле отсутствуют полностью; у `Point` только естественное выравнивание `i32`.

## Пропущенные ветки (skipped)

### Windows-only (`#ifdef _WIN32`, строки 34–38, 135–188)
- `PATH_SPLITTER "\\"`, `OS_LIB_EXT "dll"`, `MENUDLL "menu64.dll"`, `CLIENTDLL "client64.dll"`,
  `VGUI_SUPPORT_DLL "../vgui_support.dll"`;
- мэппинги `strcasecmp→_stricmp`, `strncasecmp→_strnicmp`, `open→_open`, `read→_read`;
- 11× `#pragma warning(disable: …)`; трюк `HSPRITE→WINAPI_HSPRITE` вокруг `<windows.h>`;
- MSVC<1700 шимы `round()`/`cbrt()`; `XASH_ALLOW_SAVERESTORE_OFFSETS` (только `_WIN64`).

### Прочие не-Linux платформы (внутри не-Windows ветки)
- **Apple**: `OS_LIB_EXT "dylib"`, `OPEN_COMMAND "open"`, `<sys/syslimits.h>`, `TargetConditionals.h`;
- **Haiku**: `OPEN_COMMAND "/bin/open"`, `POSTFIX "-haiku"`, `SERVERDLL`/`CLIENTDLL` с суффиксом, `PACKAGE "/Xash3D"`, `__cdecl` там **не** зачищается;
- **Android**: `POSTFIX "_hardfp"` (при `LOAD_HARDFP`), `MENUDLL/CLIENTDLL/SERVERDLL = libmenu/libclient/libserver…`, `GAMEPATH "/sdcard/xash"`, `XASH_MOBILE_PLATFORM`;
- **SailfishOS**: `GAMEPATH "/home/nemo/xash"`, `LIBPATH`, `SHAREPATH`, те же DLL-имена;
- **Emscripten**: `#include <emscripten.h>`.

### Макросы без Rust-аналога / с выводом в libc (skipped, см. NEEDS)
- `_inline` (`static inline`) и `__cdecl` (пустой на Linux) — в Rust не нужны: функции и так методы/функции, `#[inline]` где уместно;
- `_mkdir(x)`, `LoadLibrary(x)→dlopen(x, RTLD_NOW)`, `GetProcAddress→dlsym`, `FreeLibrary→dlclose`,
  `SetCurrentDirectory(x)→!chdir(x)`, `tell(a)→lseek(a,0,SEEK_CUR)` — вызовы libc; в нуле зависимостей их нет
  (от режима `_mkdir` оставлен только `MKDIR_MODE`);
- `GAMEPATH`/`LIBPATH`/`SHAREPATH`/`PACKAGE`/`POSTFIX`/`SERVERDLL` на Linux-десктопе в оригинале **не определены** — портировать нечего;
- закомментированный в оригинале `MAKEWORD` — пропущен;
- `#include <limits.h>/<dlfcn.h>/<stdlib.h>/<unistd.h>` заменены `core`/`std`.

## NEEDS
- libc-обёртки при необходимости потребителям: `dlopen`/`dlsym`/`dlclose` (аналоги `LoadLibrary`/`GetProcAddress`/`FreeLibrary`),
  `chdir`, `lseek`, `mkdir` с `MKDIR_MODE` — нужен `libc`-крейт или прямой FFI вне этого zero-deps пакета.
- Остальные платформы (Windows/macOS/Android/Haiku/Sailfish/Emscripten) — только если появится целевой билд под них.

## Тесты
`cargo test`: **5 passed, 0 failed** (0 unit, 5 интеграционных, 0 doc) — размеры/знаковость typedef'ов,
раскладка `Point`, строки путей/dll на Linux/x86_64, лимиты, `max`/`min`.
