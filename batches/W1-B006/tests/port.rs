use std::mem::{align_of, offset_of, size_of};
use w1_b006::con_nprint_t;

#[test]
fn values_and_order() {
    let n = con_nprint_t {
        index: 3,
        time_to_live: 2.5,
        color: [1.0, 0.5, 0.0],
    };
    assert_eq!(n.index, 3);
    assert_eq!(n.time_to_live, 2.5);
    assert_eq!(n.color, [1.0, 0.5, 0.0]);
    assert_eq!(offset_of!(con_nprint_t, index), 0);
    assert_eq!(offset_of!(con_nprint_t, time_to_live), 4);
    assert_eq!(offset_of!(con_nprint_t, color), 8);
}

#[test]
fn defaults_are_zero() {
    let n = con_nprint_t::default();
    assert_eq!(
        n,
        con_nprint_t {
            index: 0,
            time_to_live: 0.0,
            color: [0.0; 3],
        }
    );
}

#[test]
fn layout_matches_c() {
    assert_eq!(size_of::<con_nprint_t>(), 20);
    assert_eq!(align_of::<con_nprint_t>(), 4);
}

#[test]
fn copy_and_mutation() {
    let mut n = con_nprint_t::default();
    let c = n;
    n.index = -1;
    n.time_to_live = 1.25;
    n.color[1] = 0.75;
    assert_eq!(c.index, 0);
    assert_eq!(c.color, [0.0; 3]);
    assert_eq!(n.index, -1);
    assert_eq!(n.time_to_live, 1.25);
    assert_eq!(n.color, [0.0, 0.75, 0.0]);
}
