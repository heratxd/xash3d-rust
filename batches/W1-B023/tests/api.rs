use w1_b023::*;

#[test]
fn arch_and_paths_linux_x86_64() {
    assert!(XASH_64BIT);
    assert_eq!(ARCH_SUFFIX, "64");
    assert!(!XASH_MOBILE_PLATFORM);
    assert_eq!(PATH_SPLITTER, "/");
    assert_eq!(OS_LIB_EXT, "so");
    assert_eq!(OPEN_COMMAND, "xdg-open");
    assert_eq!(MENUDLL, "libxashmenu64.so");
    assert_eq!(CLIENTDLL, "client64.so");
    assert_eq!(VGUI_SUPPORT_DLL, "libvgui_support.so");
}

#[test]
fn limits_and_flags() {
    assert_eq!(INT_MAX, 2_147_483_647);
    assert_eq!(INT_MAX, i32::MAX);
    assert_eq!(USHRT_MAX, 65_535);
    assert_eq!(USHRT_MAX, u16::MAX);
    assert_eq!(O_BINARY, 0);
    assert_eq!(O_TEXT, 0);
    // S_IRWXU|S_IRWXG|S_IROTH|S_IXOTH = 0o700|0o070|0o004|0o001
    assert_eq!(MKDIR_MODE, 0o775);
}

#[test]
fn typedef_sizes_match_c_linux() {
    assert_eq!(core::mem::size_of::<BYTE>(), 1);
    assert_eq!(core::mem::size_of::<WORD>(), 2); // short int, signed
    assert_eq!(core::mem::size_of::<DWORD>(), 4);
    assert_eq!(core::mem::size_of::<LONG>(), 4);
    assert_eq!(core::mem::size_of::<ULONG>(), 4);
    assert_eq!(core::mem::size_of::<WPARAM>(), 4);
    assert_eq!(core::mem::size_of::<LPARAM>(), 4);
    assert_eq!(core::mem::size_of::<HANDLE>(), core::mem::size_of::<usize>());
    assert_eq!(core::mem::size_of::<HMODULE>(), core::mem::size_of::<usize>());
    assert_eq!(core::mem::size_of::<HINSTANCE>(), core::mem::size_of::<usize>());
    assert_eq!(core::mem::size_of::<LPSTR>(), core::mem::size_of::<usize>());
    // signedness: WORD/WPARAM constructed from negatives keep values
    let w: WORD = -1;
    assert_eq!(w, -1);
    let wp: WPARAM = -5;
    assert_eq!(wp, -5);
}

#[test]
fn point_layout_and_defaults() {
    let p = POINT { x: 3, y: -2 };
    assert_eq!(p.x, 3);
    assert_eq!(p.y, -2);
    assert_eq!(core::mem::size_of::<POINT>(), 8);
    assert_eq!(core::mem::offset_of!(POINT, x), 0);
    assert_eq!(core::mem::offset_of!(POINT, y), 4);
    assert_eq!(POINT::default(), POINT { x: 0, y: 0 });
    // tagPOINT alias is the same type
    let q: tagPOINT = p;
    assert_eq!(q, p);
    // null HANDLE is a valid (constructible) value; no deref here
    let h: HANDLE = core::ptr::null_mut();
    assert!(h.is_null());
}

#[test]
fn max_min_functions() {
    assert_eq!(max(1i32, 2), 2);
    assert_eq!(max(2i32, 1), 2);
    assert_eq!(max(2i32, 2), 2);
    assert_eq!(min(1i32, 2), 1);
    assert_eq!(min(2i32, 1), 1);
    assert_eq!(min(-3i64, 4i64), -3);
    assert_eq!(max(1.5f64, 2.5), 2.5);
    assert_eq!(min('b', 'a'), 'a');
}
