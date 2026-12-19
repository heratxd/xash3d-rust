# W3-B110 — loader/wine/ntdef.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/wine/ntdef.h` (93 строки) → `w3_b110`, edition 2021, zero deps. PASS 1: только файлы, `cargo test` не запускался (центральный прогон оркестратора).

## API done

- Собственные typedef'ы ntdef.h точно: `NTSTATUS` (=`LONG`), `PNTSTATUS`, `CSHORT` (=`short`/`c_short`), `PCSHORT`, `PWCHAR`; структуры `#[repr(C)]` в исходном порядке полей: `STRING` (`Length`/`MaximumLength: USHORT`, `Buffer: PSTR`) + алиасы из того же C-объявления `PSTRING`/`ANSI_STRING` (=`STRING`)/`PANSI_STRING`, `CSTRING` (`Buffer: PCSTR`) + `PCSTRING`, `UNICODE_STRING` (`Buffer: PWSTR`) + `PUNICODE_STRING`.
- `OBJECT_ATTRIBUTES` (`Length: ULONG`, `RootDirectory: HANDLE`, `ObjectName: PUNICODE_STRING`, `Attributes: ULONG`, `SecurityDescriptor`/`SecurityQualityOfService: PVOID`) + `POBJECT_ATTRIBUTES`.
- Константы точно: `OBJ_INHERIT=0x2`, `OBJ_PERMANENT=0x10`, `OBJ_EXCLUSIVE=0x20`, `OBJ_CASE_INSENSITIVE=0x40`, `OBJ_OPENIF=0x80`, `OBJ_OPENLINK=0x100`, `OBJ_KERNEL_HANDLE=0x200`, `OBJ_VALID_ATTRIBUTES=0x3F2` (тип `ULONG`; 0x3F2 = OR всех семи).
- Макрос `InitializeObjectAttributes(p,n,a,r,s)` → реальная `pub unsafe fn initialize_object_attributes(p, n, a, r, s)` с тем же порядком аргументов и присваиваний: `Length=sizeof(OBJECT_ATTRIBUTES)`, `RootDirectory=r`, `Attributes=a`, `ObjectName=n`, `SecurityDescriptor=s`, `SecurityQualityOfService=NULL`; плюс эквивалентный `OBJECT_ATTRIBUTES::new(n, a, r, s)` (значение, не указатель).
- Тесты (6, в `src/lib.rs`, без запуска в PASS 1): точные значения `OBJ_*` и OR-равенство, размеры скалярных алиасов против `c_*`, офсеты полей NT-строк, тождество `ANSI_STRING`/`STRING`, порядок/офсеты полей `OBJECT_ATTRIBUTES`, макрос-инициализация всех полей (включая `NULL` QoS и сентинел-указатели против путаницы аргументов `r`/`s`).

## Dedup (локально, помечены `integrator: dedup` у каждого типа)

- Из `windef.h`: `LONG=c_long`, `ULONG=c_ulong`, `USHORT=c_ushort`, `WCHAR=c_ushort`, `UINT=c_uint`, `HANDLE=UINT`, `PVOID=*mut c_void`, `PSTR=*mut c_char`, `PCSTR=*const c_char`, `PWSTR=*mut WCHAR`, `VOID=()` (макрос `#ifndef VOID` из самого ntdef.h).
- Из `basetsd.h` напрямую в ntdef.h ничего не используется (только транзитивно через windef.h) — поэтому его типов здесь нет.

## NEEDS

- Интегратору: свести dedup-типы выше с каноническими windef-типами мейн-крейта (один источник правды для `LONG`/`ULONG`/`HANDLE`/указателей). Критично расхождение LP64 vs LLP64: в этом порте `LONG`/`ULONG` — хостовые `c_long`/`c_ulong` (Linux loader), а `HANDLE` — `c_uint` (non-STRICT ветка windef.h; `STRICT` в дереве loader'а не определён, STRICT-ветка дала бы `HANDLE=*mut c_void`). Если при интеграции нужна Windows LLP64-семантика (`LONG=i32`, `ULONG=u32`, `HANDLE=` указатель) — размеры/офсеты `OBJECT_ATTRIBUTES` изменятся; канон должен выбрать windef-батч, не этот.
- `pshpack1.h`: в этом дереве `#pragma pack(1)` закомментирован (строка 5), `poppack.h` на GNUC — `#pragma pack()` (default), т.е. фактически естественное выравнивание → `#[repr(C)]` без `packed`. Если интегратору понадобится MSVC pack(1)-раскладка — переключить все четыре структуры на `#[repr(C, packed(1))]` (поля станут небезопасны для ссылок) и перепроверить тесты офсетов.
- Макросы без Rust-сущностей (осознанно, задокументированы в шапке `lib.rs`): `NTAPI` (`__stdcall` — на Linux x86_64 no-op), пустые `IN`/`OUT`/`OPTIONAL`, include-guard `MPLAYER_NTDEF_H`. Если где-то в дереве появятся NTAPI-функции — конвенцию вызова задаёт их порт, не этот заголовок.
- `SECURITY_DESCRIPTOR`/`SECURITY_QUALITY_OF_SERVICE` в полях `OBJECT_ATTRIBUTES` — как в C непрозрачные `PVOID`, отдельных типов не вводится.
