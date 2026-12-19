//! Порт `xash3d/loader/wrapper.h`: регистры i386 и обёртка вызова цели.

use std::ffi::c_void;

/// C: `typedef struct { uint32_t edi, esi, ebp, esp, ebx, edx, ecx, eax; } reg386_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct reg386_t {
    pub edi: u32,
    pub esi: u32,
    pub ebp: u32,
    pub esp: u32,
    pub ebx: u32,
    pub edx: u32,
    pub ecx: u32,
    pub eax: u32,
}

/// C: `typedef int (*wrapper_func_t)(void *stack_base, int stack_size, reg386_t *reg, uint32_t *flags);`
///
/// Указатели (не `NonNull`/`Option`) сохранены как в C: `reg` и `flags`
/// могут быть нулевыми у вызывающего кода.
#[allow(non_camel_case_types)]
pub type wrapper_func_t =
    unsafe extern "C" fn(*mut c_void, i32, *mut reg386_t, *mut u32) -> i32;

unsafe extern "C" {
    /// C: `extern wrapper_func_t report_entry, report_ret;`
    pub static mut report_entry: wrapper_func_t;
    /// C: `extern wrapper_func_t report_entry, report_ret;`
    pub static mut report_ret: wrapper_func_t;

    /// C: `extern void (*wrapper_target)(void);`
    pub static mut wrapper_target: unsafe extern "C" fn();

    /// C: `int wrapper(void);`
    pub fn wrapper() -> i32;
    /// C: `int null_call(void);`
    pub fn null_call() -> i32;
}
