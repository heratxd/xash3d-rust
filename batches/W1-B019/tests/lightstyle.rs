use std::mem::{align_of, offset_of, size_of};
use std::os::raw::c_char;
use w1_b019::{lightstyle_t, qboolean, FALSE, TRUE};

#[test]
fn size_align_qboolean() {
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(align_of::<qboolean>(), 4);
    assert_eq!(qboolean::False as i32, 0);
    assert_eq!(qboolean::True as i32, 1);
    assert_eq!(FALSE, qboolean::False);
    assert_eq!(TRUE, qboolean::True);
    assert_eq!(qboolean::from(true), TRUE);
    assert_eq!(qboolean::from(false), FALSE);
    assert!(bool::from(TRUE));
    assert!(!bool::from(FALSE));
}

#[test]
fn size_align_lightstyle() {
    // 256 (pattern) + 256*4 (map) + 4*4 (length, value, interp, time)
    assert_eq!(size_of::<lightstyle_t>(), 1296);
    assert_eq!(align_of::<lightstyle_t>(), 4);
}

#[test]
fn field_offsets() {
    assert_eq!(offset_of!(lightstyle_t, pattern), 0);
    assert_eq!(offset_of!(lightstyle_t, map), 256);
    assert_eq!(offset_of!(lightstyle_t, length), 1280);
    assert_eq!(offset_of!(lightstyle_t, value), 1284);
    assert_eq!(offset_of!(lightstyle_t, interp), 1288);
    assert_eq!(offset_of!(lightstyle_t, time), 1292);
}

#[test]
fn default_is_c_zero_init() {
    let ls = lightstyle_t::default();
    assert_eq!(ls.pattern, [0 as c_char; 256]);
    assert_eq!(ls.map, [0.0; 256]);
    assert_eq!(ls.length, 0);
    assert_eq!(ls.value, 0.0);
    assert_eq!(ls.interp, qboolean::False);
    assert_eq!(ls.interp, FALSE);
    assert_eq!(ls.time, 0.0);
}

#[test]
fn fields_roundtrip() {
    let mut ls = lightstyle_t::default();
    ls.pattern[0] = b'a' as c_char;
    ls.pattern[1] = b'b' as c_char;
    ls.pattern[255] = b'z' as c_char;
    ls.map[0] = 1.0;
    ls.map[128] = 0.5;
    ls.map[255] = 0.25;
    ls.length = 4;
    ls.value = 0.75;
    ls.interp = TRUE;
    ls.time = 12.5;

    assert_eq!(ls.pattern[0], b'a' as c_char);
    assert_eq!(ls.pattern[1], b'b' as c_char);
    assert_eq!(ls.pattern[2], 0 as c_char);
    assert_eq!(ls.pattern[255], b'z' as c_char);
    assert_eq!(ls.map[0], 1.0);
    assert_eq!(ls.map[128], 0.5);
    assert_eq!(ls.map[255], 0.25);
    assert_eq!(ls.length, 4);
    assert_eq!(ls.value, 0.75);
    assert!(bool::from(ls.interp));
    assert_eq!(ls.time, 12.5);
}
