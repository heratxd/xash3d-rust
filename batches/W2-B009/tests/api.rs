use w2_b009::*;
use std::mem::{align_of, offset_of, size_of};

#[test]
fn ffade_flags() {
    assert_eq!(FFADE_IN, 0x0000);
    assert_eq!(FFADE_OUT, 0x0001);
    assert_eq!(FFADE_MODULATE, 0x0002);
    assert_eq!(FFADE_STAYOUT, 0x0004);
    assert_eq!(FFADE_LONGFADE, 0x0008);
    // попарно различны, биты не пересекаются (кроме нулевого FFADE_IN)
    let flags = [FFADE_OUT, FFADE_MODULATE, FFADE_STAYOUT, FFADE_LONGFADE];
    for (i, f) in flags.iter().enumerate() {
        assert_eq!(*f, 1 << i);
        for g in &flags[i + 1..] {
            assert_eq!(f & g, 0);
        }
    }
}

#[test]
fn screen_shake_layout() {
    // C (gcc): size 6, align 2; amplitude@0, duration@2, frequency@4
    assert_eq!(size_of::<ScreenShake>(), 6);
    assert_eq!(align_of::<ScreenShake>(), 2);
    assert_eq!(offset_of!(ScreenShake, amplitude), 0);
    assert_eq!(offset_of!(ScreenShake, duration), 2);
    assert_eq!(offset_of!(ScreenShake, frequency), 4);
}

#[test]
fn screen_fade_layout() {
    // C (gcc): size 10, align 2; duration@0, holdTime@2, fadeFlags@4, r@6,g@7,b@8,a@9
    assert_eq!(size_of::<ScreenFade>(), 10);
    assert_eq!(align_of::<ScreenFade>(), 2);
    assert_eq!(offset_of!(ScreenFade, duration), 0);
    assert_eq!(offset_of!(ScreenFade, holdTime), 2);
    assert_eq!(offset_of!(ScreenFade, fadeFlags), 4);
    assert_eq!(offset_of!(ScreenFade, r), 6);
    assert_eq!(offset_of!(ScreenFade, g), 7);
    assert_eq!(offset_of!(ScreenFade, b), 8);
    assert_eq!(offset_of!(ScreenFade, a), 9);
}

#[test]
fn default_zeroed() {
    let s = ScreenShake::default();
    assert_eq!((s.amplitude, s.duration, s.frequency), (0, 0, 0));
    let f = ScreenFade::default();
    assert_eq!(
        (f.duration, f.holdTime, f.fadeFlags, f.r, f.g, f.b, f.a),
        (0, 0, FFADE_IN, 0, 0, 0, 0)
    );
}

#[test]
fn fields_roundtrip() {
    let mut s = ScreenShake { amplitude: 0x1000, duration: 0x2000, frequency: 0x0100 };
    assert_eq!(s.amplitude, 4096);
    s.amplitude = 1;
    assert_eq!(s.amplitude, 1);

    let mut f = ScreenFade {
        duration: 4096,
        holdTime: 8192,
        fadeFlags: FFADE_OUT | FFADE_STAYOUT,
        r: 255,
        g: 0,
        b: 128,
        a: 200,
    };
    assert_eq!(f.fadeFlags & FFADE_OUT, FFADE_OUT);
    assert_eq!(f.fadeFlags & FFADE_STAYOUT, FFADE_STAYOUT);
    assert_eq!(f.fadeFlags & FFADE_MODULATE, 0);
    assert_eq!((f.r, f.g, f.b, f.a), (255, 0, 128, 200));
    f.fadeFlags = FFADE_IN;
    assert_eq!(f.fadeFlags, 0);
    // Copy/Clone wire-структуры не меняют layout
    let f2 = f;
    assert_eq!(size_of_val(&f2), 10);
}

#[test]
fn gmsg_globals_zero_init() {
    // C: extern int gmsgShake/gmsgFade; — zero-init, мутируется регистрацией msg id.
    unsafe {
        assert_eq!(std::ptr::addr_of!(gmsgShake).read(), 0);
        assert_eq!(std::ptr::addr_of!(gmsgFade).read(), 0);
        std::ptr::addr_of_mut!(gmsgShake).write(7);
        std::ptr::addr_of_mut!(gmsgFade).write(9);
        assert_eq!(std::ptr::addr_of!(gmsgShake).read(), 7);
        assert_eq!(std::ptr::addr_of!(gmsgFade).read(), 9);
        std::ptr::addr_of_mut!(gmsgShake).write(0);
        std::ptr::addr_of_mut!(gmsgFade).write(0);
    }
}
