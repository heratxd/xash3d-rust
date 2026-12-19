use w1_b001::*;

#[test]
fn video_backends() {
    assert_eq!(VIDEO_NULL, 0);
    assert_eq!(VIDEO_SDL, 1);
    assert_eq!(VIDEO_ANDROID, 2);
}

#[test]
fn sound_backends() {
    assert_eq!(SOUND_NULL, 0);
    assert_eq!(SOUND_SDL, 1);
    assert_eq!(SOUND_OPENSLES, 2);
}

#[test]
fn crashhandler_backends() {
    assert_eq!(CRASHHANDLER_NULL, 0);
    assert_eq!(CRASHHANDLER_UCONTEXT, 1);
    assert_eq!(CRASHHANDLER_DBGHELP, 2);
    assert_eq!(CRASHHANDLER_WIN32, 3);
}

#[test]
fn input_backends() {
    assert_eq!(INPUT_NULL, 0);
    assert_eq!(INPUT_SDL, 1);
    assert_eq!(INPUT_ANDROID, 2);
}

#[test]
fn timer_backends() {
    assert_eq!(TIMER_NULL, 0);
    assert_eq!(TIMER_SDL, 1);
    assert_eq!(TIMER_LINUX, 2);
    assert_eq!(TIMER_WIN32, 3);
}

#[test]
fn values_distinct_within_group() {
    // В каждой группе значения 0..N попарно различны (последовательны с 0).
    let groups: [&[i32]; 5] = [
        &[VIDEO_NULL, VIDEO_SDL, VIDEO_ANDROID],
        &[SOUND_NULL, SOUND_SDL, SOUND_OPENSLES],
        &[
            CRASHHANDLER_NULL,
            CRASHHANDLER_UCONTEXT,
            CRASHHANDLER_DBGHELP,
            CRASHHANDLER_WIN32,
        ],
        &[INPUT_NULL, INPUT_SDL, INPUT_ANDROID],
        &[TIMER_NULL, TIMER_SDL, TIMER_LINUX, TIMER_WIN32],
    ];
    for g in groups {
        for (i, v) in g.iter().enumerate() {
            assert_eq!(*v, i as i32);
        }
    }
}
