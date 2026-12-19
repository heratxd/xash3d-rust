use w1_b029::{byte, screenfade_s, screenfade_t};

#[test]
fn roundtrip_all_fields() {
    let s = screenfade_t::new(1.5, 2.5, 3.5, 4.5, 10, 20, 30, 40, -7);
    assert_eq!(s.fadeSpeed, 1.5);
    assert_eq!(s.fadeEnd, 2.5);
    assert_eq!(s.fadeTotalEnd, 3.5);
    assert_eq!(s.fadeReset, 4.5);
    assert_eq!(s.fader, 10);
    assert_eq!(s.fadeg, 20);
    assert_eq!(s.fadeb, 30);
    assert_eq!(s.fadealpha, 40);
    assert_eq!(s.fadeFlags, -7);
}

#[test]
fn rgba_view_roundtrip() {
    let mut s = screenfade_s::default();
    s.set_rgba([255, 128, 64, 200]);
    assert_eq!(s.rgba(), [255, 128, 64, 200]);
    assert_eq!((s.fader, s.fadeg, s.fadeb, s.fadealpha), (255, 128, 64, 200));
    // Обратный путь: отдельные поля читаются массивом тем же.
    s.fader = 1;
    assert_eq!(s.rgba()[0], 1);
}

#[test]
fn byte_alias_is_u8() {
    let b: byte = 0xFF;
    assert_eq!(size_of_b(), 1);
    assert_eq!(b, 255);

    fn size_of_b() -> usize {
        std::mem::size_of::<byte>()
    }
}

#[test]
fn copy_and_struct_literal() {
    let a = screenfade_t {
        fadeSpeed: -1.0,
        fadeEnd: 0.0,
        fadeTotalEnd: 0.0,
        fadeReset: 0.0,
        fader: 0,
        fadeg: 0,
        fadeb: 0,
        fadealpha: 255,
        fadeFlags: 0,
    };
    let b = a;
    assert_eq!(a, b);
    assert_eq!(a.rgba(), [0, 0, 0, 255]);
}
