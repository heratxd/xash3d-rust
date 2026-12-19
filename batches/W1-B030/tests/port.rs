use std::mem::{align_of, offset_of, size_of};
use w1_b030::mstudioevent_t;

#[test]
fn layout_size_align() {
    // C (gcc, Linux): 4 + 4 + 4 + 64 = 76, без паддинга.
    assert_eq!(size_of::<mstudioevent_t>(), 76);
    assert_eq!(align_of::<mstudioevent_t>(), 4);
}

#[test]
fn layout_offsets() {
    assert_eq!(offset_of!(mstudioevent_t, frame), 0);
    assert_eq!(offset_of!(mstudioevent_t, event), 4);
    assert_eq!(offset_of!(mstudioevent_t, r#type), 8);
    assert_eq!(offset_of!(mstudioevent_t, options), 12);
}

#[test]
fn field_array_size() {
    let e = mstudioevent_t::default();
    assert_eq!(e.options.len(), 64);
}

#[test]
fn default_is_zeroed() {
    let e = mstudioevent_t::default();
    assert_eq!(
        e,
        mstudioevent_t {
            frame: 0,
            event: 0,
            r#type: 0,
            options: [0; 64],
        }
    );
    assert!(e.options.iter().all(|&c| c == 0));
}

#[test]
fn copy_and_mutate_fields() {
    let mut e = mstudioevent_t::default();
    e.frame = 12;
    e.event = 1001;
    e.r#type = 1;
    e.options[0] = b'v' as i8;
    e.options[1] = b'1' as i8;

    let h = e; // Copy
    assert_eq!(h.frame, 12);
    assert_eq!(h.event, 1001);
    assert_eq!(h.r#type, 1);
    assert_eq!(h.options[0], b'v' as i8);
    assert_eq!(h.options[1], b'1' as i8);
    assert_eq!(e, h);
}

#[test]
fn negative_values_roundtrip() {
    let e = mstudioevent_t {
        frame: -1,
        event: -1001,
        r#type: -1,
        options: [b'a' as i8; 64],
    };
    assert_eq!(e.frame, -1);
    assert_eq!(e.event, -1001);
    assert_eq!(e.r#type, -1);
    assert!(e.options.iter().all(|&c| c == b'a' as i8));
}
