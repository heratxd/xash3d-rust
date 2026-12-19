# W3-B225 — `xash3d/ports/msvc6/dbghelp.h` (1536 строк, Wine, LGPL) → Rust

Крейт `w3_b225`, edition 2021, **ZERO deps**, один `src/lib.rs` (2809 строк).
PASS 1: только записаны файлы; локальная проверка — `rustc --edition 2021 --test`
вне крейта (6/6 passed), `cargo test` — центральный прогон оркестратора.

## API (подсчитано скриптом по lib.rs + сверка с C-хедером)

| Что | Кол-во |
|---|---|
| `pub const` | **163** (в т.ч. 2 dedup: `MAX_PATH=260`, `EXCEPTION_MAXIMUM_PARAMETERS=15`) |
| `pub type` (алиасы, из них указательные `P*`/`LP*`) | **159** (133) |
| `pub struct` | **83**: 66 из хедера + 5 придуманных имён для анонимных struct + 12 dedup |
| `pub union` (все анонимные/`_CPU_INFORMATION`) | **6** |
| `pub enum` (`#[repr(u32)]`: `ADDRESS_MODE`, `SYM_TYPE`, `MINIDUMP_CALLBACK_TYPE`, `MINIDUMP_STREAM_TYPE`, `IMAGEHLP_SYMBOL_TYPE_INFO`) | **5**, вариантов **66** |
| callback-typedefs (`Option<extern "system" fn...>`) | **48** |
| `extern "system"` функций | **155** |

Сверка полноты (скрипт): все 192 object-like `#define` хедера, кроме
(см. ниже); кандидатные имена функций C (`... WINAPI Name(`) — 155/155
присутствуют в Rust; недостающие defines — только `__WINE_DBGHELP_H`
(include guard) и 2 закомментированных.

## Как портировано

- Structs — `#[repr(C)]`, порядок/типы полей дословно; `[1]` flexible
  массивы (`Name[1]`, `Modules[1]` и т.п.) оставлены `[T; 1]`.
- MiniDump-раздел обёрнут в C в `pshpack4.h`/`poppack.h` → там
  `#[repr(C, packed(4))]` (дисковый формат; поля читать через `addr_of!`).
- Флаговые enum-и, комбинируемые вызывающими (`MINIDUMP_TYPE`,
  `THREAD_WRITE_FLAGS`, `MODULE_WRITE_FLAGS`) — `pub type = u32` + consts
  с точными C-именами (`MiniDumpWithFullMemory` и т.д.); `sevInfo..sevMax`
  — `DWORD` consts. Остальные enum — `#[repr(u32)]` с вариантами = C.
- Функции: `WINAPI`/`CALLBACK` → `extern "system"` (stdcall на 32 бит,
  C на 64). Портированы **обе** ветки заголовка: 64-битные функции и
  32-битные из `#else` (строки 1488–1528).
- Дед-typedefs `IMAGEHLP_CONTEXT = c_void` (`typedef VOID ...`),
  `PIMAGEHLP_CONTEXT = *mut c_void`.

## Не портировано (осознанно, как в C)

- `__WINE_DBGHELP_H` — include guard.
- Пустые SAL-макросы `__in/__out/__in_bcount(x)/...` (24 шт.) — пустые аннотации, Rust-предмета нет.
- `IMAGEAPI`/`DBHLPAPI = WINAPI` — свёрнуто в `extern "system"`.
- Макро-слой переименования `_IMAGEHLP64` (`#define ADDRESS ADDRESS64`,
  `#define SymLoadModule SymLoadModule64`, ~40 шт., строки 1447–1486 и
  по файлу): в Rust обе ветки (32 и 64) лежат рядом с собственными
  сигнатурами; алиасы-ренеймы дублировали бы имена 32-битной ветки.
- `SYMOPT_ALLOW_ABSOLUTE_SYMBOLS`, `SYMOPT_IGNORE_NT_SYMPATH` — в C
  внутри `/* latest SDK defines: ... */`, отсутствуют.
- `#if 0` блок `IMAGEHLP_GET_TYPE_INFO_PARAMS` — мёртвый код в оригинале.

## NEEDS (интегратору)

1. **DEDUP базовых типов** (помечены в коде): `DWORD/ULONG/WORD/USHORT/
   BYTE/UCHAR/PUCHAR/CHAR/PCHAR/PSTR/PCSTR/WCHAR/PWSTR/PCWSTR/PWCHAR/
   BOOLEAN/BOOL/LONG/DWORD64/ULONG64/HANDLE/HMODULE/HWND/PVOID/VOID/
   PDWORD/PLONG/PDWORD64/PULONG/PULONG64/UINT_PTR/ULONG_PTR/PULONG_PTR`,
   `LIST_ENTRY`, `GUID` (16 байт), `VS_FIXEDFILEINFO` (полная, 52 байта —
   из winver.h), `MAX_PATH`, `EXCEPTION_MAXIMUM_PARAMETERS`.
2. **DEDUP opaque-заглушки** (размер 0, только указатели): `IMAGE_NT_HEADERS`,
   `IMAGE_SECTION_HEADER`, `IMAGE_FUNCTION_ENTRY`, `FPO_DATA`,
   `IMAGE_COFF_SYMBOLS_HEADER`, `IMAGE_DEBUG_DIRECTORY`,
   `EXCEPTION_RECORD`. **Особо**: `CONTEXT` — заглушка, но вставлен
   по значению в `MINIDUMP_THREAD_CALLBACK`/`_EX_`; реальный
   arch-зависимый `CONTEXT` из winnt.h изменит размеры этих двух структур.
3. **Придуманные имена** для анонимных union/struct C:
   `MINIDUMP_CALLBACK_INPUT_UNION`, `MINIDUMP_CALLBACK_OUTPUT_UNION`,
   `MINIDUMP_CALLBACK_OUTPUT_DUMMYSTRUCTNAME`, `MINIDUMP_HEADER_UNION`,
   `MINIDUMP_SYSTEM_INFO_UNION`, `MINIDUMP_SYSTEM_INFO_UNION1`,
   `MINIDUMP_SYSTEM_INFO_DUMMYSTRUCTNAME{,1}`,
   `MINIDUMP_CPU_X86_INFO`, `MINIDUMP_CPU_OTHER_INFO`
   (тег `_CPU_INFORMATION` сохранён). Имена полей C (`DUMMYUNIONNAME`, `Cpu`) сохранены.
4. **Квирки вендорного хедера сохранены дословно**: `SymGetScope(HANDLE,
   ULONG64, DWORD, PSYMBOL_INFO)` — 4 параметра; `SymGetSourceVarFromToken`
   — 6 параметров (не 7 из нового SDK); `FindFileInPath` —
   `lpdwSecondError: DWORD`; `MINIDUMP_CALLBACK_INPUT.CallbackType: ULONG`
   (не enum).
5. `extern "system"` функции требуют линковки с `dbghelp.dll` (Windows);
   в крей-те они только объявлены, ссылок нет.
6. Тесты предполагают 64-битные указатели (`size_of::<MODLOAD_DATA>()==24` и т.п.).
