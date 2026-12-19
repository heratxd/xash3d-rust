//! Внешняя проверка публичного API w2_b061 (world.c / world.h).
use w2_b061::*;

#[test]
fn api_surface() {
    // Константы world.h
    assert_eq!(MOVE_NORMAL, 0);
    assert_eq!(MOVE_MISSILE, 2);
    assert_eq!(FMOVE_IGNORE_GLASS, 0x100);
    assert_eq!(MAX_EVENT_QUEUE, 64);
    assert_eq!(ET_NAME[3], "beam");

    // RankForContents: user contents выше всех стандартных.
    assert_eq!(rank_for_contents(CONTENTS_SOLID), 12);
    assert!(rank_for_contents(123) > rank_for_contents(CONTENTS_SOLID));

    // MoveBounds + BoxOnPlaneSide + check_angles
    let (bmin, bmax) = move_bounds(&[0.0; 3], &[-16.0; 3], &[16.0; 3], &[10.0; 3]);
    assert_eq!(bmin, [-17.0; 3]);
    assert_eq!(bmax, [27.0; 3]);
    let p = mplane_t {
        normal: [0.0, 0.0, 1.0],
        dist: 0.0,
        type_: 3,
        signbits: 0,
        pad: [0; 2],
    };
    assert_eq!(box_on_plane_side_macro(&[-1.0; 3], &[1.0; 3], &p), 3);
    assert!(check_angles(-180.0));
    assert!(!check_angles(0.0));

    // CombineTraces
    let mut cli = trace_t { fraction: 1.0, ..Default::default() };
    let mut tr = trace_t { fraction: 0.25, ..Default::default() };
    let out = world_combine_traces(&mut cli, &mut tr, std::ptr::null_mut());
    assert_eq!(out.fraction, 0.25);

    // HullTrace / RecursiveHullCheck на минимальном LocalHull (dedup).
    let hull = LocalHull {
        clipnodes: vec![dclipnode_t { planenum: 0, children: [-2, -1] }],
        planes: vec![mplane_t {
            normal: [1.0, 0.0, 0.0],
            dist: 0.0,
            type_: 0,
            signbits: 0,
            pad: [0; 2],
        }],
        firstclipnode: 0,
        lastclipnode: 0,
        ..Default::default()
    };
    assert_eq!(hull.point_contents(0, &[5.0, 0.0, 0.0]), CONTENTS_SOLID);
    let mut trace = trace_t { fraction: 1.0, ..Default::default() };
    let cleared = sv_recursive_hull_check(&hull, 0, 0.0, 1.0, &[-10.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &mut trace);
    assert!(!cleared); // удар о solid-сторону
    assert!(trace.fraction < 1.0);

    // Линки (unsafe, как C-указатели)
    unsafe {
        let head = Box::into_raw(Box::new(link_t::default()));
        let n = Box::into_raw(Box::new(link_t::default()));
        clear_link(head);
        insert_link_before(n, head);
        remove_link(n);
        assert_eq!((*head).next, head);
        drop(Box::from_raw(head));
        drop(Box::from_raw(n));
    }

    // Event queue types
    let st = event_state_t::default();
    assert_eq!(st.ei.len(), MAX_EVENT_QUEUE);
    assert_eq!(st.ei[0].index, 0);
}
