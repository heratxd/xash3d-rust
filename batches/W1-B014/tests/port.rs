use std::mem::{align_of, offset_of, size_of};
use w1_b014::{event_args_s, event_args_t, FEVENT_ANGLES, FEVENT_ORIGIN};

#[test]
fn flag_constants() {
    assert_eq!(FEVENT_ORIGIN, 1);
    assert_eq!(FEVENT_ANGLES, 2);
    assert_eq!(FEVENT_ORIGIN & FEVENT_ANGLES, 0);
}

#[test]
fn default_is_zeroed() {
    let a = event_args_t::default();
    assert_eq!(a.flags, 0);
    assert_eq!(a.entindex, 0);
    assert_eq!(a.origin, [0.0; 3]);
    assert_eq!(a.angles, [0.0; 3]);
    assert_eq!(a.velocity, [0.0; 3]);
    assert_eq!(a.ducking, 0);
    assert_eq!(a.fparam1, 0.0);
    assert_eq!(a.fparam2, 0.0);
    assert_eq!(a.iparam1, 0);
    assert_eq!(a.iparam2, 0);
    assert_eq!(a.bparam1, 0);
    assert_eq!(a.bparam2, 0);
}

#[test]
fn layout_matches_c() {
    // 18 * 4 байта, все поля по 4 байта, без паддинга.
    assert_eq!(size_of::<event_args_t>(), 72);
    assert_eq!(align_of::<event_args_t>(), 4);
    assert_eq!(offset_of!(event_args_t, flags), 0);
    assert_eq!(offset_of!(event_args_t, entindex), 4);
    assert_eq!(offset_of!(event_args_t, origin), 8);
    assert_eq!(offset_of!(event_args_t, angles), 20);
    assert_eq!(offset_of!(event_args_t, velocity), 32);
    assert_eq!(offset_of!(event_args_t, ducking), 44);
    assert_eq!(offset_of!(event_args_t, fparam1), 48);
    assert_eq!(offset_of!(event_args_t, fparam2), 52);
    assert_eq!(offset_of!(event_args_t, iparam1), 56);
    assert_eq!(offset_of!(event_args_t, iparam2), 60);
    assert_eq!(offset_of!(event_args_t, bparam1), 64);
    assert_eq!(offset_of!(event_args_t, bparam2), 68);
    // Алиас тега структуры — тот же тип.
    assert_eq!(size_of::<event_args_s>(), size_of::<event_args_t>());
}

#[test]
fn values_and_flags() {
    let mut a = event_args_t {
        flags: FEVENT_ORIGIN | FEVENT_ANGLES,
        entindex: 42,
        origin: [1.0, 2.0, 3.0],
        angles: [0.0, 90.0, 0.0],
        velocity: [4.0, 5.0, 6.0],
        ducking: 1,
        fparam1: 1.5,
        fparam2: -2.5,
        iparam1: -7,
        iparam2: 8,
        bparam1: 1,
        bparam2: 0,
    };
    assert_eq!(a.flags & FEVENT_ORIGIN, FEVENT_ORIGIN);
    assert_eq!(a.flags & FEVENT_ANGLES, FEVENT_ANGLES);
    assert_eq!(a.entindex, 42);
    assert_eq!(a.velocity, [4.0, 5.0, 6.0]);

    // Copy: копия не меняется при мутации оригинала.
    let c = a;
    a.fparam1 = 9.0;
    assert_eq!(c.fparam1, 1.5);
    assert_eq!(a.fparam1, 9.0);
}
