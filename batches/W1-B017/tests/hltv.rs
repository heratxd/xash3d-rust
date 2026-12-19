use w1_b017::*;

#[test]
fn client_types_exact() {
    assert_eq!(TYPE_CLIENT, 0);
    assert_eq!(TYPE_PROXY, 1);
    // 2 is intentionally unused in C.
    assert_eq!(TYPE_COMMENTATOR, 3);
    assert_eq!(TYPE_DEMO, 4);
}

#[test]
fn svc_hltv_subcommands_exact() {
    assert_eq!(HLTV_ACTIVE, 0);
    assert_eq!(HLTV_STATUS, 1);
    assert_eq!(HLTV_LISTEN, 2);
}

#[test]
fn svc_director_subcommands_exact() {
    let cmds = [
        DRC_CMD_NONE,
        DRC_CMD_START,
        DRC_CMD_EVENT,
        DRC_CMD_MODE,
        DRC_CMD_CAMERA,
        DRC_CMD_TIMESCALE,
        DRC_CMD_MESSAGE,
        DRC_CMD_SOUND,
        DRC_CMD_STATUS,
        DRC_CMD_BANNER,
        DRC_CMD_STUFFTEXT,
        DRC_CMD_CHASE,
        DRC_CMD_INEYE,
        DRC_CMD_MAP,
        DRC_CMD_CAMPATH,
        DRC_CMD_WAYPOINTS,
    ];
    for (n, c) in cmds.iter().enumerate() {
        assert_eq!(*c, n as i32, "DRC_CMD #{n}");
    }
    assert_eq!(DRC_CMD_LAST, 15);
    assert_eq!(DRC_CMD_LAST, DRC_CMD_WAYPOINTS);
}

#[test]
fn event_flags_exact() {
    assert_eq!(DRC_FLAG_PRIO_MASK, 0x0F);
    assert_eq!(DRC_FLAG_SIDE, 1 << 4);
    assert_eq!(DRC_FLAG_DRAMATIC, 1 << 5);
    assert_eq!(DRC_FLAG_SLOWMOTION, 1 << 6);
    assert_eq!(DRC_FLAG_FACEPLAYER, 1 << 7);
    assert_eq!(DRC_FLAG_INTRO, 1 << 8);
    assert_eq!(DRC_FLAG_FINAL, 1 << 9);
    assert_eq!(DRC_FLAG_NO_RANDOM, 1 << 10);

    // Mask covers prio 0..=15 and does not overlap the flags above it.
    let above = DRC_FLAG_SIDE
        | DRC_FLAG_DRAMATIC
        | DRC_FLAG_SLOWMOTION
        | DRC_FLAG_FACEPLAYER
        | DRC_FLAG_INTRO
        | DRC_FLAG_FINAL
        | DRC_FLAG_NO_RANDOM;
    assert_eq!(DRC_FLAG_PRIO_MASK & above, 0);
    assert_eq!(above.count_ones(), 7);
}

#[test]
fn waypoint_flags_exact() {
    assert_eq!(DRC_FLAG_STARTPATH, 1);
    assert_eq!(DRC_FLAG_SLOWSTART, 2);
    assert_eq!(DRC_FLAG_SLOWEND, 4);
    assert_eq!(
        DRC_FLAG_STARTPATH | DRC_FLAG_SLOWSTART | DRC_FLAG_SLOWEND,
        0b111
    );
}
