# W3-B124 — `xash3d/loader/wine/winnt.h` → Rust (crate `w3_b124`)

## Файлы
- `Cargo.toml` — package `w3_b124`, edition 2021, zero dependencies.
- `src/lib.rs` — порт (3763 строки) + `#[cfg(test)]` (7 тестов).
- `SUMMARY.md` — этот файл.

Источник: `winnt.h`, 2663 строки (Win32 NT-определения Wine/MPlayer: CONTEXT всех архитектур,
exception handling, PE/COFF форматы, security/ACL/ACE, token, access rights, registry).
Имена типов/полей/констант сохранены 1:1 с C (`#![allow(non_camel_case_types,
non_snake_case, non_upper_case_globals, unused_parens)]`).

## API done (подсчёт по `grep '^pub …'` в `src/lib.rs`)
- **Const: 833 имени** (см. «Полнота» ниже): числовые/строковые `#define` всех разделов
  (DLL_PROCESS_*, PROCESSOR_*, HEAP_*, PF_*, CONTEXT86_*, STATUS_* ×~190, DBG_*,
  IMAGE_* (DOS/NT/section/symbol/relocation/debug/archive/resource), SECURITY_*/SID_*/ACL_*,
  GENERIC_*/DELETE/READ_CONTROL/…, FILE_*/KEY_*/REG_* и т.д.), типы по умолчанию `i64`
  (как C `int`-макросы), строковые — `&str`, гарды (`MPLAYER_WINNT_H`, `SECURITY_DEFINED`,
  `SID_*_DEFINED`) — `bool = true`, `SECURITY_DESCRIPTOR_MIN_LENGTH` — `size_of`.
  Также 6 инициализаторов `SECURITY_*_SID_AUTHORITY` как `SID_IDENTIFIER_AUTHORITY { Value: […] }`.
- **Типы `pub type`: 163** — 62 dedup-типа из `windef.h` (ниже) + typedef-алиасы файла
  (`BOOLEAN/PBOOLEAN`, `PCONTEXT/PHANDLE`, `PACCESS_TOKEN`, `ACCESS_MASK/PACCESS_MASK`,
  `SECURITY_INFORMATION`, `SECURITY_DESCRIPTOR_CONTROL`, `LUID/PLUID`,
  `SECURITY_CONTEXT_TRACKING_MODE`, указатели `PIMAGE_*_…`, `LPTOP_LEVEL_EXCEPTION_FILTER` и т.д.),
  все 168 различных typedef-имён источника присутствуют (проверено аудитом, см. ниже).
- **Struct: 83 `pub struct`** (вкл. вложенные сгенерированные и 2 форвард-заглушки),
  **union: 14 `pub union`**, **enum: 4** (`TOKEN_INFORMATION_CLASS`, `TOKEN_TYPE`,
  `SECURITY_IMPERSONATION_LEVEL`, `SID_NAME_USE`; `#[repr(i32)]`, значения 1:1).
  Все — `#[repr(C)]`, поля 1:1 с C (включая `Self_` у `NT_TIB` вместо `Self`).
  Function-pointer typedef: `PEXCEPTION_HANDLER`, `PTOP_LEVEL_EXCEPTION_FILTER`,
  `PIMAGE_TLS_CALLBACK` — `extern "C" fn` (CALLBACK/WINAPI на Linux).
- **Макросы-функции → `pub fn`/`const fn`: 53** + 2 `macro_rules!`:
  регистровые аксессоры `CONTEXT86` (`EAX_reg`…`ESP_reg`, `AX_reg`…, `AL/AH_reg`…,
  `SET/RESET_CFLAG/ZFLAG`, `ISV86`, `V86BASE`, `GET_IP`), `IMAGE_FIRST_SECTION`,
  `BTYPE/ISPTR/ISFCN/ISARY/ISTAG/INCREF/DECREF`, `IMAGE_SNAP_BY_ORDINAL`, `IMAGE_ORDINAL`,
  `RtlEqualMemory/RtlMoveMemory/RtlCopyMemory/RtlFillMemory/RtlZeroMemory`;
  `FIELD_OFFSET!`/`CONTAINING_RECORD!` — `macro_rules!` на `core::mem::offset_of!`.
- **Прототипы** (строки 1046–1048): `UnhandledExceptionFilter`, `SetUnhandledExceptionFilter` —
  объявлены в `extern "C"`, реализаций нет (как в заголовке).

## Решения / ветки (важно для склейки)
1. **LP64-ветка dedup(windef.h)**: локальные типы из `windef.h` с меткой `DEDUP(windef.h)`:
   `DWORD`/`ULONG` = `c_ulong`, `LONG` = `c_long` (8 байт на x86_64 Linux),
   `HANDLE` = не-STRICT `UINT`, `VOID` = `c_void`, `WIN_BOOL` = `c_int`, указательные
   алиасы (`PVOID`, `LPSTR`, …, `FARPROC = extern "C" fn() -> LRESULT`). Это буквальный
   `windef.h` дерева; следствие — `IMAGE_*`-структуры имеют LP64-размеры, не wire-размеры PE.
2. **CONTEXT**: основная ветка x86 — `pub type CONTEXT = CONTEXT86` (строка 223, `ARCH_X86_32`);
   остальные архитектуры сохранены полными структурами `CONTEXT_ALPHA` (237), `CONTEXT_MIPS` (334),
   `CONTEXT_PPC` (429), `CONTEXT_SPARC` (570); дублирующиеся константы не-x86 веток переименованы
   с префиксами `CONTEXT_ALPHA_*` / `CONTEXT_MIPS_*` / `CONTEXT_PPC_*` / `CONTEXT_SPARC_*`
   (17 дополнительных имён: CONTROL/FLOATING_POINT/INTEGER/FULL ×4 + PPC DEBUG_REGISTERS),
   значения не потеряны. Fallback `typedef void CONTEXT` (строка 624) не эмитится — конфликтует с основным алиасом.
3. **TCHAR**: без UNICODE — основная (`TCHAR=CHAR`, `PTSTR=LPSTR`, `PCTSTR=LPCSTR`, …);
   UNICODE-ветка — суффикс `_UNICODE` (`TCHAR_UNICODE=WCHAR` и т.д.).
4. **Pack**: `pshpack1.h`/`pshpack2.h` в этом дереве для GCC содержат закомментированные
   `//#pragma pack(1/2)` — все структуры `#[repr(C)]` с естественным выравниванием, без `packed`.
5. **Битфилды**: группы `unsigned`-битфилдов свёрнуты в поле `_bitfieldN: u32` + методы
   геттер/сеттер под исходными именами (`FPO_DATA.cbProlog/cbRegs/fHasSEH/fUseBP/reserved/cbFrame`,
   `IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s.NameOffset/NameIsString`, `_u2_s.OffsetToDirectory/DataIsDirectory`).
6. **Анонимные вложенные struct/union** получили имена по пути поля: `IMAGE_SYMBOL_N`,
   `IMAGE_SYMBOL_N_Name`, `IMAGE_SECTION_HEADER_Misc`, `IMAGE_AUX_SYMBOL_Sym_Misc_LnSz`,
   `IMAGE_AUX_SYMBOL_Sym_FcnAry_Function`, `NT_TIB_DUMMYUNIONNAME`,
   `LARGE_INTEGER_DUMMYSTRUCTNAME` и т.п. Теговые алиасы сохранены (`tagMESSAGE_RESOURCE_*` и др.).
7. Ошибки оригинала: `STATUS_DEVICE_CONFIGURATION_ERROR0xC0000182` (нет пробела, строка 925) —
   эмитированы оба имени (`STATUS_DEVICE_CONFIGURATION_ERROR` предполагаемое + буквальное как в C);
   у `KEY_EXECUTE` (2640–2642) одна лишняя `)` в оригинале — убрана; `0XC00000A2` → `0xC00000A2`;
   `ULARGE_INTEGER.QuadPart: LONGLONG` и алиас `PISECURITY_DESCRIPTOR_RELATIVE` — как в источнике.

## Полнота (аудит отсутствия усечения)
- Источник: 911 вхождений `#define` (838 object-like + 73 function-like), 882 различных имён.
- Object-like: 833 Rust-const имени = 815 эмитированных имён источника (818 различных минус
  3 пропущенных, ниже) + 17 arch-суффиксных `CONTEXT_<ARCH>_*` + 1 дополнительное
  `STATUS_DEVICE_CONFIGURATION_ERROR` (см. п.7). Точные дубли пропущены: `ANYSIZE_ARRAY` (2047),
  `ACL_REVISION1`/`ACL_REVISION2` (2391–2392).
- Function-like: 64 различных имени; портировано 53 `fn` + 2 макроса (см. выше).
- Typedef: 168 различных имён (включая теги `struct/enum …`) — все присутствуют в `src/lib.rs`
  (аудит по stripped-тексту источника: missing = []).

## Не портировано (явно)
- `QUAD_PSR_OFFSET = HighSoftFpcr`, `QUAD_FLAGS_OFFSET = HighFir` (строки 318–319) — идентификаторы
  не определены в файле (Alpha-оффсеты чужой платформы), константами не стали.
- `GET_CONTEXT` (строки 725–730, SPARC statement-макрос с `memset`/`__builtin_return_address`),
  `TEXT(x)` (строка 88/93, stringize), `ASM_NAME`, `ASM_GLOBAL_FUNC`,
  `DEFINE_REGS_ENTRYPOINT` и `_0.._4` (генерация asm-entrypoint'ов, x86 и SPARC варианты) —
  statement/asm-макросы, в Rust не портируются. SPARC-вариант `GET_IP` (строка 758) — то же имя,
  портирован x86-вариант (строка 755).
- Блок `NtCurrentTeb` (строки 1073–1085) в оригинале целиком внутри `/* … */` — не портирован.
- `struct EXCEPTION_REGISTRATION_RECORD` (используется только указателем в `NT_TIB`) и `struct TEB`
  (строка 1072, только форвард) — непрозрачные zaglushki `pub struct … { pub _opaque: [u8; 0] }`.

## NEEDS
1. **LP64 vs канонический Win32** для dedup-типов: сейчас буквальный `windef.h` (`DWORD=c_ulong`,
   `LONG=c_long`); если центральной склейке нужны wire-размеры PE (`IMAGE_NT_HEADERS` и т.д.) —
   заменить на `u32`/`i32` только в `IMAGE_*`-структурах или везде, решение за оркестратором.
2. Центральная dedup-замена типов `DEDUP(windef.h)` общими типами windef-порта
   (включая `FARPROC`, `HANDLE` STRICT-вариант `*mut c_void` при необходимости).
3. Основная ветка `CONTEXT`: сейчас x86 (`CONTEXT86`); если loader собирается под другую
   архитектуру — переключить алиас на `CONTEXT_ALPHA/MIPS/PPC/SPARC` (все присутствуют).
4. Имена сгенерированных вложенных типов (п.6 выше) и `_bitfieldN`+аксессоры (п.5) —
   при необходимости переименовать у потребителей; `NT_TIB.Self_` вместо `Self`.
5. Если понадобится MSVC-совместимая упаковка — добавить `packed(1)/packed(2)` секциям под
   `pshpack1/pshpack2` (сейчас, как GCC-ветка источника, естественное выравнивание).
6. `UnhandledExceptionFilter`/`SetUnhandledExceptionFilter` — только объявления; линковка/реализация вне файла.

## Проверка
PASS 1: файлы записаны; локально прогнан `cargo test` с `CARGO_TARGET_DIR` вне batch —
7 тестов прошли, 0 failed (проверены константы STATUS/CONTEXT/IMAGE, enum-значения,
bitfield-аксессоры FPO_DATA/RESOURCE_DIRECTORY_ENTRY, Rtl*Memory, FIELD_OFFSET!).
Центральный `cargo test` оркестратором — отдельно, как задумано.
