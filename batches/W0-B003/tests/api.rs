use w0_b003::{kbutton_s, kbutton_t};

#[test]
fn alias_and_fields() {
    let k: kbutton_t = kbutton_s {
        down: [1, -1],
        state: 1,
    };
    assert_eq!(k.down, [1, -1]);
    assert_eq!(k.state, 1);
    assert_eq!(kbutton_t::default(), kbutton_t { down: [0; 2], state: 0 });
}
