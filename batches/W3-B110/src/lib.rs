//! Порт `xash3d/loader/wine/ntdef.h` (93 строки) — Wine/MPlayer NT-типы
//! низкого уровня: `NTSTATUS`, NT-строки (`STRING`/`CSTRING`/
//! `UNICODE_STRING`) и `OBJECT_ATTRIBUTES` с флагами `OBJ_*`.
//!
//! Граница порта:
//! - Собственные typedef'ы/константы/макрос файле перенесены точно
//!   (имена, значения, порядок полей и аргументов макроса).
//! - Типы из включённых `basetsd.h`/`windef.h` (`LONG`, `ULONG`, `USHORT`,
//!   `WCHAR`, `HANDLE`, `PSTR`/`PCSTR`/`PWSTR`/`PVOID`, `VOID`) — локальные
//!   минимальные dedup-алиасы, помечены `integrator: dedup` у каждого:
//!   при слиянии заменить каноническими из windef-порта мейн-крейта.
//!   Семантика — хост loader'а (Linux LP64, как компилируется этот Wine):
//!   `long` → `c_long`, `unsigned long` → `c_ulong`, `unsigned int` →
//!   `c_uint` (см. шапку windef-ветки в NEEDS в SUMMARY.md).
//! - Пустые макросы `IN`/`OUT`/`OPTIONAL` и `VOID`-определение как
//!   макрос — Rust-сущностей не имеют (только комментарий ниже);
//!   `NTAPI` (`__stdcall`) на Linux x86_64 SysV — no-op, calling
//!   convention в Rust не моделируется (как в соседних W3-батчах).
//! - `#include "pshpack1.h"`: в этом дереве `#pragma pack(1)` в нём
//!   закомментирован (строка 5), а `poppack.h` на GNUC делает
//!   `#pragma pack()` (default). Т.е. фактически компилируется с
//!   естественным выравниванием — структуры здесь `#[repr(C)]` без
//!   `packed`. Если интегратору нужна MSVC pack(1)-семантика — см. NEEDS.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_long, c_short, c_uint, c_ulong, c_ushort, c_void};

// =====================================================================
// dedup: типы из включённых заголовков windef.h / basetsd.h
// (integrator: свести с каноническими windef-типами мейн-крейта)
// =====================================================================

/// integrator: dedup with `wine/windef.h` — C: `#define VOID void`
/// (в ntdef.h, под `#ifndef VOID`; в windef.h тот же `void` — typedef).
/// Как возвратная позиция — `()`; в указательной позиции канон Rust —
/// [`PVOID`] как `*mut c_void`.
pub type VOID = ();

/// integrator: dedup with `wine/windef.h` — C: `typedef long LONG;`
/// (`long` хоста — `c_long`; LP64 Linux loader).
pub type LONG = c_long;

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned long ULONG;`
/// (`unsigned long` хоста — `c_ulong`; LP64 Linux loader).
pub type ULONG = c_ulong;

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned short USHORT;`
pub type USHORT = c_ushort;

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned short WCHAR;`
/// (16-битные символы, комментарий в windef.h: «we really need 16 bit»).
pub type WCHAR = c_ushort;

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned int UINT;`
/// (нужен только как база [`HANDLE`] в non-STRICT ветке windef.h).
pub type UINT = c_uint;

/// integrator: dedup with `wine/windef.h` — C: `typedef UINT HANDLE;`
/// (ветка без `STRICT`: в дереве loader'а `STRICT` нигде не
/// определяется; STRICT-ветка windef.h — `typedef VOID* HANDLE` =
/// `*mut c_void`, см. NEEDS).
pub type HANDLE = UINT;

/// integrator: dedup with `wine/windef.h` — C: `typedef VOID *PVOID;`
/// (каноническая Rust-форма `void*` — `*mut c_void`).
pub type PVOID = *mut c_void;

/// integrator: dedup with `wine/windef.h` — C: `typedef CHAR *PSTR;`
/// (`CHAR` = `char` = `c_char`).
pub type PSTR = *mut c_char;

/// integrator: dedup with `wine/windef.h` — C: `typedef const CHAR *PCSTR;`
pub type PCSTR = *const c_char;

/// integrator: dedup with `wine/windef.h` — C: `typedef WCHAR *PWSTR;`
pub type PWSTR = *mut WCHAR;

// =====================================================================
// ntdef.h: собственные typedef'ы
// =====================================================================

/// C: `typedef LONG NTSTATUS;`
pub type NTSTATUS = LONG;

/// C: `typedef NTSTATUS *PNTSTATUS;`
pub type PNTSTATUS = *mut NTSTATUS;

/// C: `typedef short CSHORT;` (`short` хоста — `c_short`, 16 бит).
pub type CSHORT = c_short;

/// C: `typedef CSHORT *PCSHORT;`
pub type PCSHORT = *mut CSHORT;

/// C: `typedef WCHAR * PWCHAR;`
pub type PWCHAR = *mut WCHAR;

/// C: `typedef struct STRING { ... } STRING, *PSTRING, ANSI_STRING,
/// *PANSI_STRING;` — т.е. `ANSI_STRING` — тот же тип, что `STRING`,
/// а `PANSI_STRING` — тот же указатель, что `PSTRING`.
///
/// NT lowlevel string (комментарий оригинала): если строка завершается
/// нулём — `Length` завершающий 0 не включает.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct STRING {
    /// C: `USHORT Length;`
    pub Length: USHORT,
    /// C: `USHORT MaximumLength;`
    pub MaximumLength: USHORT,
    /// C: `PSTR Buffer;`
    pub Buffer: PSTR,
}

/// C: `typedef STRING *PSTRING;` (в том же объявлении, что [`STRING`]).
pub type PSTRING = *mut STRING;

/// C: `typedef STRING ANSI_STRING;` (в том же объявлении, что [`STRING`]).
pub type ANSI_STRING = STRING;

/// C: `typedef STRING *PANSI_STRING;` (в том же объявлении, что [`STRING`]).
pub type PANSI_STRING = *mut STRING;

/// C: `typedef struct CSTRING { ... } CSTRING, *PCSTRING;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CSTRING {
    /// C: `USHORT Length;`
    pub Length: USHORT,
    /// C: `USHORT MaximumLength;`
    pub MaximumLength: USHORT,
    /// C: `PCSTR Buffer;`
    pub Buffer: PCSTR,
}

/// C: `typedef CSTRING *PCSTRING;`
pub type PCSTRING = *mut CSTRING;

/// C: `typedef struct UNICODE_STRING { ... } UNICODE_STRING,
/// *PUNICODE_STRING;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UNICODE_STRING {
    /// C: `USHORT Length; /* bytes */`
    pub Length: USHORT,
    /// C: `USHORT MaximumLength; /* bytes */`
    pub MaximumLength: USHORT,
    /// C: `PWSTR Buffer;`
    pub Buffer: PWSTR,
}

/// C: `typedef UNICODE_STRING *PUNICODE_STRING;`
pub type PUNICODE_STRING = *mut UNICODE_STRING;

// =====================================================================
// ntdef.h: константы объектов (OBJ_*)
// =====================================================================

/// C: `#define OBJ_INHERIT 0x00000002L`
pub const OBJ_INHERIT: ULONG = 0x0000_0002;
/// C: `#define OBJ_PERMANENT 0x00000010L`
pub const OBJ_PERMANENT: ULONG = 0x0000_0010;
/// C: `#define OBJ_EXCLUSIVE 0x00000020L`
pub const OBJ_EXCLUSIVE: ULONG = 0x0000_0020;
/// C: `#define OBJ_CASE_INSENSITIVE 0x00000040L`
pub const OBJ_CASE_INSENSITIVE: ULONG = 0x0000_0040;
/// C: `#define OBJ_OPENIF 0x00000080L`
pub const OBJ_OPENIF: ULONG = 0x0000_0080;
/// C: `#define OBJ_OPENLINK 0x00000100L`
pub const OBJ_OPENLINK: ULONG = 0x0000_0100;
/// C: `#define OBJ_KERNEL_HANDLE 0x00000200L`
pub const OBJ_KERNEL_HANDLE: ULONG = 0x0000_0200;
/// C: `#define OBJ_VALID_ATTRIBUTES 0x000003F2L`
/// (бит-в-бит: OR всех семи вышеназванных флагов).
pub const OBJ_VALID_ATTRIBUTES: ULONG = 0x0000_03F2;

/// C: `typedef struct OBJECT_ATTRIBUTES { ... } OBJECT_ATTRIBUTES;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OBJECT_ATTRIBUTES {
    /// C: `ULONG Length;`
    pub Length: ULONG,
    /// C: `HANDLE RootDirectory;`
    pub RootDirectory: HANDLE,
    /// C: `PUNICODE_STRING ObjectName;`
    pub ObjectName: PUNICODE_STRING,
    /// C: `ULONG Attributes;`
    pub Attributes: ULONG,
    /// C: `PVOID SecurityDescriptor; /* type SECURITY_DESCRIPTOR */`
    pub SecurityDescriptor: PVOID,
    /// C: `PVOID SecurityQualityOfService; /* type SECURITY_QUALITY_OF_SERVICE */`
    pub SecurityQualityOfService: PVOID,
}

/// C: `typedef OBJECT_ATTRIBUTES *POBJECT_ATTRIBUTES;`
pub type POBJECT_ATTRIBUTES = *mut OBJECT_ATTRIBUTES;

impl OBJECT_ATTRIBUTES {
    /// Конструктор-значение, эквивалентный макросу
    /// `InitializeObjectAttributes` (см. [`initialize_object_attributes`]):
    /// `Length = sizeof(OBJECT_ATTRIBUTES)`, `SecurityQualityOfService = NULL`,
    /// остальные поля — аргументы в порядке `(n, a, r, s)` макроса.
    pub const fn new(
        object_name: PUNICODE_STRING,
        attributes: ULONG,
        root_directory: HANDLE,
        security_descriptor: PVOID,
    ) -> Self {
        Self {
            Length: std::mem::size_of::<Self>() as ULONG,
            RootDirectory: root_directory,
            ObjectName: object_name,
            Attributes: attributes,
            SecurityDescriptor: security_descriptor,
            SecurityQualityOfService: std::ptr::null_mut(),
        }
    }
}

/// C: макрос `InitializeObjectAttributes(p, n, a, r, s)` — побуквенно:
///
/// ```text
/// (p)->Length = sizeof(OBJECT_ATTRIBUTES);
/// (p)->RootDirectory = r;
/// (p)->Attributes = a;
/// (p)->ObjectName = n;
/// (p)->SecurityDescriptor = s;
/// (p)->SecurityQualityOfService = NULL;
/// ```
///
/// Порядок аргументов сохранён как в макросе: `(p, n, a, r, s)`.
/// Порядок присваиваний — как в оригинале (важно только если `p`
/// алиасится с чем-то из аргументов — в C то же самое).
///
/// # Safety
/// `p` обязан быть валидным для записи [`OBJECT_ATTRIBUTES`]
/// (как разыменование в C); `n`/`s` — просто копируемые указатели,
/// их валидность — ответственность вызывающего, как в C.
pub unsafe fn initialize_object_attributes(
    p: POBJECT_ATTRIBUTES,
    n: PUNICODE_STRING,
    a: ULONG,
    r: HANDLE,
    s: PVOID,
) {
    (*p).Length = std::mem::size_of::<OBJECT_ATTRIBUTES>() as ULONG;
    (*p).RootDirectory = r;
    (*p).Attributes = a;
    (*p).ObjectName = n;
    (*p).SecurityDescriptor = s;
    (*p).SecurityQualityOfService = std::ptr::null_mut();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};
    use std::ptr;

    fn align_up(value: usize, align: usize) -> usize {
        debug_assert!(align.is_power_of_two());
        (value + align - 1) & !(align - 1)
    }

    #[test]
    fn obj_constants_exact_values() {
        assert_eq!(OBJ_INHERIT, 0x0000_0002);
        assert_eq!(OBJ_PERMANENT, 0x0000_0010);
        assert_eq!(OBJ_EXCLUSIVE, 0x0000_0020);
        assert_eq!(OBJ_CASE_INSENSITIVE, 0x0000_0040);
        assert_eq!(OBJ_OPENIF, 0x0000_0080);
        assert_eq!(OBJ_OPENLINK, 0x0000_0100);
        assert_eq!(OBJ_KERNEL_HANDLE, 0x0000_0200);
        assert_eq!(OBJ_VALID_ATTRIBUTES, 0x0000_03F2);
        // 0x03F2 — ровно OR всех семи флагов выше, лишних/пропущенных нет.
        assert_eq!(
            OBJ_VALID_ATTRIBUTES,
            OBJ_INHERIT
                | OBJ_PERMANENT
                | OBJ_EXCLUSIVE
                | OBJ_CASE_INSENSITIVE
                | OBJ_OPENIF
                | OBJ_OPENLINK
                | OBJ_KERNEL_HANDLE
        );
    }

    #[test]
    fn scalar_aliases_match_c_underlying() {
        assert_eq!(size_of::<NTSTATUS>(), size_of::<c_long>());
        assert_eq!(size_of::<CSHORT>(), 2);
        assert_eq!(size_of::<CSHORT>(), size_of::<c_short>());
        assert_eq!(size_of::<WCHAR>(), 2);
        assert_eq!(size_of::<USHORT>(), 2);
        assert_eq!(size_of::<HANDLE>(), size_of::<c_uint>());
        assert_eq!(size_of::<VOID>(), 0);
        assert_eq!(size_of::<PNTSTATUS>(), size_of::<*mut NTSTATUS>());
        assert_eq!(size_of::<PCSHORT>(), size_of::<*mut CSHORT>());
        assert_eq!(size_of::<PWCHAR>(), size_of::<*mut WCHAR>());
        assert_eq!(size_of::<PSTR>(), size_of::<*mut c_char>());
        assert_eq!(size_of::<PCSTR>(), size_of::<*const c_char>());
        assert_eq!(size_of::<PWSTR>(), size_of::<*mut WCHAR>());
        assert_eq!(size_of::<PVOID>(), size_of::<*mut c_void>());
    }

    #[test]
    fn string_struct_offsets() {
        // Length@0, MaximumLength@2, Buffer — после двух USHORT,
        // выровнен по указателю (естественное выравнивание repr(C)).
        let buf_off = align_up(2 * size_of::<USHORT>(), align_of::<PSTR>());
        assert_eq!(offset_of!(STRING, Length), 0);
        assert_eq!(offset_of!(STRING, MaximumLength), size_of::<USHORT>());
        assert_eq!(offset_of!(STRING, Buffer), buf_off);
        assert_eq!(offset_of!(CSTRING, Buffer), align_up(4, align_of::<PCSTR>()));
        assert_eq!(
            offset_of!(UNICODE_STRING, Buffer),
            align_up(4, align_of::<PWSTR>())
        );
        assert_eq!(offset_of!(UNICODE_STRING, Length), 0);
        assert_eq!(offset_of!(CSTRING, MaximumLength), 2);
    }

    #[test]
    fn ansi_string_is_string_itself() {
        // ANSI_STRING/PANSI_STRING — те же типы, что STRING/PSTRING.
        let s: STRING = STRING::default();
        let a: ANSI_STRING = s;
        assert_eq!(a, s);
        assert_eq!(size_of::<ANSI_STRING>(), size_of::<STRING>());
        let p: PSTRING = ptr::null_mut();
        let pa: PANSI_STRING = p;
        assert!(pa.is_null());
        fn take_ansi(_: PANSI_STRING) {}
        take_ansi(p); // PSTRING взаимозаменяем с PANSI_STRING без каста
    }

    #[test]
    fn object_attributes_field_order_offsets() {
        // Поля строго в C-порядке; каждое следующее — после предыдущего
        // с выравниванием по своему типу (repr(C), без packed).
        let root_off = align_up(size_of::<ULONG>(), align_of::<HANDLE>());
        let name_off = align_up(root_off + size_of::<HANDLE>(), align_of::<PUNICODE_STRING>());
        let attr_off = align_up(name_off + size_of::<PUNICODE_STRING>(), align_of::<ULONG>());
        let sd_off = align_up(attr_off + size_of::<ULONG>(), align_of::<PVOID>());
        let qos_off = align_up(sd_off + size_of::<PVOID>(), align_of::<PVOID>());
        assert_eq!(offset_of!(OBJECT_ATTRIBUTES, Length), 0);
        assert_eq!(offset_of!(OBJECT_ATTRIBUTES, RootDirectory), root_off);
        assert_eq!(offset_of!(OBJECT_ATTRIBUTES, ObjectName), name_off);
        assert_eq!(offset_of!(OBJECT_ATTRIBUTES, Attributes), attr_off);
        assert_eq!(offset_of!(OBJECT_ATTRIBUTES, SecurityDescriptor), sd_off);
        assert_eq!(
            offset_of!(OBJECT_ATTRIBUTES, SecurityQualityOfService),
            qos_off
        );
    }

    #[test]
    fn initialize_macro_assigns_every_field() {
        let name = 0x1234usize as PUNICODE_STRING;
        let sd = 0x9ABCusize as PVOID;
        let root: HANDLE = 0x5678;
        let attrs = OBJ_CASE_INSENSITIVE | OBJ_OPENIF;
        let mut obj = OBJECT_ATTRIBUTES::default();
        // Порядок аргументов макроса C: (p, n, a, r, s).
        unsafe { initialize_object_attributes(&mut obj, name, attrs, root, sd) };
        assert_eq!(obj.Length, size_of::<OBJECT_ATTRIBUTES>() as ULONG);
        assert_eq!(obj.RootDirectory, root);
        assert_eq!(obj.Attributes, attrs);
        assert_eq!(obj.ObjectName, name);
        assert_eq!(obj.SecurityDescriptor, sd);
        assert!(obj.SecurityQualityOfService.is_null());
        // new() обязан дать тот же результат.
        assert_eq!(obj, OBJECT_ATTRIBUTES::new(name, attrs, root, sd));
    }
}
