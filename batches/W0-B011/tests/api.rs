//! External-crate smoke tests for the public crtlib surface.

use w0_b011::*;

#[test]
fn public_surface_smoke() {
    assert_eq!(q_atoi_str("0x2A"), 42);
    assert_eq!(q_atof_str("-1.25"), -1.25f32);
    assert_eq!(q_strcmp(b"abc", b"abc"), 0);
    assert_eq!(q_strchr(b"hello", b'e'), Some(1));
    assert_eq!(q_strstr(b"hello world", b"world"), Some(6));
    assert!(q_stricmpext_str("map_*.bsp", "map_de_dust.bsp"));
    assert_eq!(q_pretifymem(2048.0, 2), "2 Kb");
    assert_eq!(va(format_args!("{}+{}={}", 1, 2, 3)), "1+2=3");
    let mut buf = [0u8; 32];
    assert_eq!(q_snprintf(&mut buf, format_args!("id={}", 9)), 4);
    assert_eq!(&buf[..5], b"id=9\0");
    assert_eq!(q_atov_vec(b"1 2.5 -3", 3), vec![1.0, 2.5, -3.0]);
}
