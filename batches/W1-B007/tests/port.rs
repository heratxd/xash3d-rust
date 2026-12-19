use std::mem::{align_of, offset_of, size_of};
use std::os::raw::{c_char, c_int};
use std::ptr;
use w1_b007::*;

#[test]
fn flag_values_match_c_bits() {
    assert_eq!(FCVAR_ARCHIVE, 1 << 0);
    assert_eq!(FCVAR_USERINFO, 1 << 1);
    assert_eq!(FCVAR_SERVER, 1 << 2);
    assert_eq!(FCVAR_EXTDLL, 1 << 3);
    assert_eq!(FCVAR_CLIENTDLL, 1 << 4);
    assert_eq!(FCVAR_PROTECTED, 1 << 5);
    assert_eq!(FCVAR_SPONLY, 1 << 6);
    assert_eq!(FCVAR_PRINTABLEONLY, 1 << 7);
    assert_eq!(FCVAR_UNLOGGED, 1 << 8);
    assert_eq!(FCVAR_NOEXTRAWHITESPACE, 1 << 9);

    let all = [
        FCVAR_ARCHIVE,
        FCVAR_USERINFO,
        FCVAR_SERVER,
        FCVAR_EXTDLL,
        FCVAR_CLIENTDLL,
        FCVAR_PROTECTED,
        FCVAR_SPONLY,
        FCVAR_PRINTABLEONLY,
        FCVAR_UNLOGGED,
        FCVAR_NOEXTRAWHITESPACE,
    ];
    let mask = all.iter().fold(0, |acc, f| acc | f);
    assert_eq!(mask, (1 << 10) - 1);
    for (i, f) in all.iter().enumerate() {
        assert_eq!(*f, 1 << i);
    }
}

#[test]
fn layout_size_align_offsets() {
    let p = size_of::<*const c_char>();
    assert_eq!(align_of::<cvar_t>(), align_of::<*const c_char>());
    assert_eq!(size_of::<cvar_t>(), 3 * p + size_of::<c_int>() + size_of::<f32>());
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<cvar_t>(), 32);
    #[cfg(target_pointer_width = "32")]
    assert_eq!(size_of::<cvar_t>(), 20);

    assert_eq!(offset_of!(cvar_t, name), 0);
    assert_eq!(offset_of!(cvar_t, string), p);
    assert_eq!(offset_of!(cvar_t, flags), 2 * p);
    assert_eq!(offset_of!(cvar_t, value), 2 * p + 4);
    assert_eq!(offset_of!(cvar_t, next), 2 * p + 8);
}

#[test]
fn default_is_zeroed() {
    let v = cvar_t::default();
    assert!(v.name.is_null());
    assert!(v.string.is_null());
    assert_eq!(v.flags, 0);
    assert_eq!(v.value, 0.0);
    assert!(v.next.is_null());
}

#[test]
fn construct_copy_and_link_smoke() {
    static NAME: &[u8] = b"sv_cheats\0";
    static VALUE: &[u8] = b"1\0";

    let mut second = cvar_t {
        name: NAME.as_ptr().cast::<c_char>(),
        string: VALUE.as_ptr().cast::<c_char>(),
        flags: FCVAR_SERVER,
        value: 1.0,
        next: ptr::null_mut(),
    };
    let mut first = cvar_t::default();
    first.name = NAME.as_ptr().cast::<c_char>();
    first.string = ptr::null();
    first.flags = FCVAR_ARCHIVE | FCVAR_NOEXTRAWHITESPACE;
    first.value = 0.5;
    first.next = &mut second;

    assert_eq!(first.flags, FCVAR_ARCHIVE | FCVAR_NOEXTRAWHITESPACE);
    assert_eq!(first.value, 0.5);
    assert!(!first.next.is_null());
    assert_eq!(first.next, &mut second as *mut cvar_t);

    // The struct is a plain C value: copying duplicates the scalars.
    let copy = second;
    assert_eq!(copy.name, second.name);
    assert_eq!(copy.string, second.string);
    assert_eq!(copy.flags, FCVAR_SERVER);
    assert_eq!(copy.value, 1.0);
    assert!(copy.next.is_null());
    second.value = 2.0;
    assert_eq!(second.value, 2.0);
    assert_eq!(copy.value, 1.0);
}
