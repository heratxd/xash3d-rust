//! Port of `xash3d/common/kbutton.h`.
//!
//! C `int` is mapped to `i32`. No functions/macros in the original header;
//! the include guard is not ported.

#![allow(non_camel_case_types)]

/// C: `typedef struct kbutton_s { int down[2]; int state; } kbutton_t;`
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct kbutton_s {
    /// key nums holding it down
    pub down: [i32; 2],
    /// low bit is down state
    pub state: i32,
}

/// C: `kbutton_t`
pub type kbutton_t = kbutton_s;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn layout() {
        assert_eq!(size_of::<kbutton_t>(), 12);
        assert_eq!(align_of::<kbutton_t>(), 4);
        assert_eq!(offset_of!(kbutton_t, down), 0);
        assert_eq!(offset_of!(kbutton_t, state), 8);
    }

    #[test]
    fn default_zeroed() {
        let k = kbutton_t::default();
        assert_eq!(k.down, [0, 0]);
        assert_eq!(k.state, 0);
    }

    #[test]
    fn field_order_and_mutation() {
        let mut k = kbutton_t {
            down: [65, 66],
            state: 1,
        };
        assert_eq!(k.down[0], 65);
        assert_eq!(k.down[1], 66);
        assert_eq!(k.state & 1, 1); // low bit is down state (documented in C)
        k.state = 0;
        assert_eq!(k.state, 0);
    }
}
