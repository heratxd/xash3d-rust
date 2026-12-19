use std::cell::{Cell, RefCell};
use w1_b040::*;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn approx(a: Vec3, b: Vec3) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 1e-4, "vec {:?} != {:?}", a, b);
    }
}

fn brush_model() -> ModelInfo {
    ModelInfo {
        name: "models/water.bsp".into(),
        kind: ModelKind::Brush,
        flags: 0,
    }
}
fn studio_model(hitbox: bool) -> ModelInfo {
    ModelInfo {
        name: "models/barney.mdl".into(),
        kind: ModelKind::Studio,
        flags: if hitbox { STUDIO_TRACE_HITBOX } else { 0 },
    }
}
fn ent(index: i32, solid: i32, skin: i32) -> ClEntity {
    let mut e = ClEntity::default();
    e.index = index;
    e.curstate.solid = solid as i16;
    e.curstate.skin = skin as i16;
    e.curstate.modelindex = 5;
    e.curstate.mins = v(-16.0, -16.0, 0.0);
    e.curstate.maxs = v(16.0, 16.0, 32.0);
    e.curstate.origin = v(100.0, 0.0, 0.0);
    e
}

// Mock engine: overrides only what each test needs; unimplemented
// trait methods keep their neutral no-hit/identity defaults.
#[derive(Default)]
struct Mock {
    world_contents: i32,
    hull_contents: i32,
    hull_offset: Vec3,
    trace_usehulls: RefCell<Vec<i32>>,
    trace_ent_lens: RefCell<Vec<usize>>,
    player_move_calls: Cell<i32>,
    solid_entities_calls: Cell<i32>,
    solid_players_calls: Cell<i32>,
    ideal_pitch_calls: Cell<i32>,
    post_calls: RefCell<Vec<(f64, u32, bool)>>,
    sound_calls: Cell<i32>,
    event_calls: Cell<i32>,
    init_called: Cell<bool>,
    rec_fraction: f32,
    rec_normal: Vec3,
    rec_dist: f32,
}
impl Mock {
    fn new() -> Self {
        Mock {
            rec_fraction: 0.5,
            rec_normal: v(0.0, 0.0, 1.0),
            rec_dist: 5.0,
            ..Default::default()
        }
    }
}
impl PmoveEngine for Mock {
    fn world_point_contents(&self, _p: Vec3) -> i32 {
        self.world_contents
    }
    fn hull_point_contents(&self, _h: &HullHandle, _n: i32, _p: Vec3) -> i32 {
        self.hull_contents
    }
    fn hull_for_bsp(&self, _pe: &PhysEnt, _pmove: &PlayerMove) -> (HullHandle, Vec3) {
        (
            HullHandle {
                firstclipnode: 7,
                id: 1,
            },
            self.hull_offset,
        )
    }
    fn player_trace_ext(
        &self,
        pmove: &PlayerMove,
        _s: Vec3,
        _e: Vec3,
        _f: i32,
        ents: &[PhysEnt],
        _ig: i32,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        self.trace_usehulls.borrow_mut().push(pmove.usehull);
        self.trace_ent_lens.borrow_mut().push(ents.len());
        PmTrace {
            fraction: 1.0,
            ent: -1,
            ..Default::default()
        }
    }
    fn recursive_hull_check(
        &self,
        _h: &HullHandle,
        _n: i32,
        _pn: i32,
        _ps: i32,
        _s: Vec3,
        _e: Vec3,
        t: &mut TraceResult,
    ) {
        t.fraction = self.rec_fraction;
        t.plane_normal = self.rec_normal;
        t.plane_dist = self.rec_dist;
    }
    fn trace_texture(&self, _pe: &PhysEnt, _s: Vec3, _e: Vec3) -> Option<String> {
        Some("*1".to_string())
    }
    fn play_sound(
        &self,
        _p: &PlayerMove,
        _c: i32,
        _s: &str,
        _vol: f32,
        _a: f32,
        _f: i32,
        _pi: i32,
    ) {
        self.sound_calls.set(self.sound_calls.get() + 1);
    }
    fn playback_event_full(
        &self,
        _f: i32,
        _ci: i32,
        _e: &ClEntity,
        _ei: u16,
        _d: f32,
        _o: Vec3,
        _a: Vec3,
        _fp1: f32,
        _fp2: f32,
        _i1: i32,
        _i2: i32,
        _b1: i32,
        _b2: i32,
    ) {
        self.event_calls.set(self.event_calls.get() + 1);
    }
    fn player_move(&self, pmove: &mut PlayerMove, _server: bool) {
        self.player_move_calls.set(self.player_move_calls.get() + 1);
        // deterministic stand-in for game physics: origin.x += forwardmove*frametime
        pmove.origin.x += pmove.cmd.forwardmove * pmove.frametime;
        pmove.onground = 0;
    }
    fn post_run_cmd(
        &self,
        _from: &LocalState,
        _to: &mut LocalState,
        _cmd: &UserCmd,
        runfuncs: bool,
        time: f64,
        seed: u32,
    ) {
        self.post_calls.borrow_mut().push((time, seed, runfuncs));
    }
    fn player_move_init(&self, _pmove: &mut PlayerMove) {
        self.init_called.set(true);
    }
    fn set_solid_entities(&self, _pmove: &mut PlayerMove) {
        self.solid_entities_calls
            .set(self.solid_entities_calls.get() + 1);
    }
    fn set_solid_players(&self, _pmove: &mut PlayerMove, _playernum: i32) {
        self.solid_players_calls
            .set(self.solid_players_calls.get() + 1);
    }
    fn set_ideal_pitch(&self) {
        self.ideal_pitch_calls.set(self.ideal_pitch_calls.get() + 1);
    }
    fn get_hull_bounds(&self, i: i32) -> Option<(Vec3, Vec3)> {
        if i == 1 {
            Some((v(-16.0, -16.0, -36.0), v(16.0, 16.0, 36.0)))
        } else {
            None
        }
    }
}

#[test]
fn rank_for_contents_values() {
    assert_eq!(rank_for_contents(CONTENTS_EMPTY), 0);
    assert_eq!(rank_for_contents(CONTENTS_WATER), 1);
    assert_eq!(rank_for_contents(CONTENTS_CURRENT_DOWN), 8);
    assert_eq!(rank_for_contents(CONTENTS_LAVA), 10);
    assert_eq!(rank_for_contents(CONTENTS_SOLID), 12);
    assert_eq!(rank_for_contents(-100), 13);
}

#[test]
fn clear_and_push_pop_counts() {
    let mut pm = PlayerMove::default();
    pm.physents.push(PhysEnt::default());
    pm.visents.push(PhysEnt::default());
    pm.visents.push(PhysEnt::default());
    let mut st = PmovePushState::default();
    assert!(st.push(&pm));
    assert!(!st.push(&pm)); // warned, no-op
    pm.physents.push(PhysEnt::default());
    assert!(st.pop(&mut pm));
    assert_eq!(pm.physents.len(), 1);
    assert_eq!(pm.visents.len(), 2);
    assert!(!st.pop(&mut pm));
    cl_clear_phys_ents(&mut pm);
    assert_eq!(pm.num_physent(), 0);
    assert_eq!(pm.num_touch(), 0);
}

#[test]
fn matrix_entity_yaw90() {
    let m = matrix_from_entity(v(0.0, 90.0, 0.0), v(10.0, 0.0, 0.0), 1.0);
    approx(
        matrix_vector_i_transform(&m, v(11.0, 0.0, 0.0)),
        v(0.0, -1.0, 0.0),
    );
    let (n, d) = matrix_transform_positive_plane(&m, v(1.0, 0.0, 0.0), 2.0);
    approx(n, v(0.0, 1.0, 0.0));
    // dist = 2*scale(1) + (0*10 + 1*0 + 0*0) = 2
    assert!((d - 2.0).abs() < 1e-3);
}

#[test]
fn copy_entity_solid_variants() {
    // SOLID_BSP: model set, mins/maxs cleared, DAMAGE_YES for non-player.
    let e = ent(3, SOLID_BSP, 0);
    let pe = cl_copy_entity_to_phys_ent(&e, Some(&brush_model())).unwrap();
    assert!(pe.model.is_some());
    assert_eq!(pe.mins, Vec3::ZERO);
    assert_eq!(pe.takedamage, DAMAGE_YES);
    assert_eq!(pe.info, 3);
    assert_eq!(pe.name, "models/water.bsp");

    // SOLID_BBOX studio hitbox non-player: studiomodel set, mins copied.
    let e2 = ent(4, SOLID_BBOX, 0);
    let pe2 = cl_copy_entity_to_phys_ent(&e2, Some(&studio_model(true))).unwrap();
    assert!(pe2.studiomodel.is_some());
    assert_eq!(pe2.mins, v(-16.0, -16.0, 0.0));

    // Player: name "player", index, DAMAGE_AIM; SOLID_CUSTOM studio.
    let mut e3 = ent(2, SOLID_CUSTOM, 0);
    e3.player = true;
    let pe3 = cl_copy_entity_to_phys_ent(&e3, Some(&studio_model(false))).unwrap();
    assert_eq!(pe3.name, "player");
    assert_eq!(pe3.player, 2);
    assert_eq!(pe3.takedamage, DAMAGE_AIM);
    assert!(pe3.model.is_none());
    assert!(pe3.studiomodel.is_some());

    // No model -> false (None).
    assert!(cl_copy_entity_to_phys_ent(&e, None).is_none());
}

#[test]
fn add_links_filters_and_buckets() {
    // world(0) skip, trigger skip, owner=playernum+1 skip, player skip,
    // zero-hull skip, SOLID_NOT+skin=water -> moveent only, BSP -> vis+phys.
    let mut world = ent(0, SOLID_BSP, 0);
    let mut trig = ent(1, SOLID_TRIGGER, 0);
    let mut owned = ent(2, SOLID_BBOX, 0);
    owned.curstate.owner = 1; // playernum 0
    let mut pl = ent(3, SOLID_BBOX, 0);
    pl.player = true;
    let mut zero = ent(4, SOLID_BBOX, 0);
    zero.curstate.mins = Vec3::ZERO;
    zero.curstate.maxs = Vec3::ZERO;
    let water = ent(5, SOLID_NOT, CONTENTS_WATER);
    let bsp = ent(6, SOLID_BSP, 0);
    let notskin = ent(7, SOLID_NOT, CONTENTS_EMPTY);
    let _ = (&mut world, &mut trig);
    let all: Vec<ClEntity> = vec![world, trig, owned, pl, zero, water, bsp, notskin];
    let mut pm = PlayerMove::default();
    let numbers: Vec<i32> = all.iter().map(|e| e.index).collect();
    cl_add_links_to_pmove(
        &mut pm,
        &numbers,
        &|idx| all.iter().find(|e| e.index == idx).cloned(),
        |_e| Some(brush_model()),
        0,
        32,
    );
    assert_eq!(pm.visents.len(), 2); // water + bsp
    assert_eq!(pm.physents.len(), 1); // bsp
    assert_eq!(pm.moveents.len(), 1);
    assert_eq!(pm.moveents[0].info, 5);
}

#[test]
fn set_solid_players_filters() {
    let mut pm = PlayerMove::default();
    pm.physents.push(PhysEnt::default()); // world slot
    let mk = |idx: i32, msgs: i32, movetype: i32, effects: i32, solid: i16| {
        let mut e = ent(idx, SOLID_BBOX, 0);
        e.player = true;
        e.curstate.messagenum = msgs;
        e.curstate.movetype = movetype;
        let mut st = EntityState::default();
        st.effects = effects;
        st.solid = solid;
        (e, st)
    };
    let (self_e, self_st) = mk(1, 10, MOVETYPE_NONE + 3, 0, 1); // playernum 0 skipped
    let (ok_e, ok_st) = mk(2, 10, 3, 0, 1);
    let (stale_e, stale_st) = mk(3, 9, 3, 0, 1);
    let (nodraw_e, nodraw_st) = mk(4, 10, 3, EF_NODRAW, 1);
    let (ghost_e, ghost_st) = mk(5, 10, 3, 0, 0);
    let ents = vec![self_e, ok_e.clone(), stale_e, nodraw_e, ghost_e];
    let states = vec![self_st, ok_st, stale_st, nodraw_st, ghost_st];
    cl_set_solid_players(
        &mut pm,
        0,
        true,
        5,
        10,
        &|idx| ents.iter().find(|e| e.index == idx).cloned(),
        |j| states[j as usize],
        |_e| Some(brush_model()),
    );
    assert_eq!(pm.physents.len(), 2); // world + the one valid player
    assert_eq!(pm.physents[1].info, ok_e.index);
    // disabled cvar: early return
    let mut pm2 = PlayerMove::default();
    cl_set_solid_players(
        &mut pm2,
        0,
        false,
        5,
        10,
        &|_| None,
        |_| EntityState::default(),
        |_| Some(brush_model()),
    );
    assert_eq!(pm2.physents.len(), 0);
}

#[test]
fn true_point_contents_ranking_and_water() {
    let mock = Mock {
        world_contents: CONTENTS_EMPTY,
        hull_contents: CONTENTS_WATER,
        hull_offset: v(10.0, 0.0, 0.0),
        ..Mock::new()
    };
    let mut pm = PlayerMove::default();
    pm.usehull = 1;
    let mut pe = PhysEnt::default();
    pe.solid = SOLID_NOT;
    pe.skin = CONTENTS_WATER;
    pe.model = Some(brush_model());
    pe.info = 9;
    pm.moveents.push(pe);
    // hull says water (not empty) -> rank(water) > rank(empty)
    let c = cl_true_point_contents(&mock, &mut pm, v(0.0, 0.0, 0.0));
    assert_eq!(c, CONTENTS_WATER);
    assert_eq!(pm.usehull, 1); // restored
    assert_eq!(cl_water_entity(&mock, &mut pm, Some(v(0.0, 0.0, 0.0))), 9);
    assert_eq!(cl_water_entity(&mock, &mut pm, None), -1);

    // hull empty everywhere -> world contents wins, no water entity
    let mock2 = Mock {
        world_contents: CONTENTS_SOLID,
        hull_contents: CONTENTS_EMPTY,
        ..Mock::new()
    };
    assert_eq!(
        cl_true_point_contents(&mock2, &mut pm, v(0.0, 0.0, 0.0)),
        CONTENTS_SOLID
    );
    assert_eq!(cl_water_entity(&mock2, &mut pm, Some(v(1.0, 1.0, 1.0))), -1);

    // disabled moveent (solid != SOLID_NOT) ignored
    pm.moveents[0].solid = SOLID_BSP;
    assert_eq!(cl_water_entity(&mock, &mut pm, Some(v(0.0, 0.0, 0.0))), -1);
}

#[test]
fn point_contents_current_becomes_water() {
    let mock = Mock {
        world_contents: CONTENTS_CURRENT_90,
        hull_contents: CONTENTS_EMPTY,
        ..Mock::new()
    };
    let mut pm = PlayerMove::default();
    let mut truec = 0;
    let c = pfn_point_contents(&mock, &mut pm, v(0.0, 0.0, 0.0), Some(&mut truec));
    assert_eq!(c, CONTENTS_WATER);
    assert_eq!(truec, CONTENTS_CURRENT_90);
    // outside current range: unchanged
    let mock2 = Mock {
        world_contents: CONTENTS_LAVA,
        ..Mock::new()
    };
    assert_eq!(
        pfn_point_contents(&mock2, &mut pm, v(0.0, 0.0, 0.0), None),
        CONTENTS_LAVA
    );
}

#[test]
fn get_water_entity_index_guard() {
    let mock = Mock {
        world_contents: CONTENTS_EMPTY,
        hull_contents: CONTENTS_WATER,
        ..Mock::new()
    };
    let mut pm = PlayerMove::default();
    let mut pe = PhysEnt::default();
    pe.solid = SOLID_NOT;
    pe.skin = CONTENTS_WATER;
    pe.model = Some(brush_model());
    pe.info = 2;
    pm.moveents.push(pe);
    let mut ents = vec![
        ClEntity::default(),
        ClEntity::default(),
        ClEntity::default(),
    ];
    ents[2].index = 2;
    let got = cl_get_water_entity(&mock, &mut pm, v(0.0, 0.0, 0.0), &ents);
    assert_eq!(got.map(|e| e.index), Some(2));
    pe_info_zero(&mut pm);
    assert!(cl_get_water_entity(&mock, &mut pm, v(0.0, 0.0, 0.0), &ents).is_none());
}
fn pe_info_zero(pm: &mut PlayerMove) {
    pm.moveents[0].info = 0;
}

#[test]
fn trace_line_usehull2_and_restore_and_dispatch() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    pm.usehull = 1;
    pm.physents.push(PhysEnt::default());
    pm.visents.push(PhysEnt::default());
    pm.visents.push(PhysEnt::default());
    let _ = cl_trace_line(&mock, &mut pm, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), 0);
    assert_eq!(pm.usehull, 1);
    let _ = pfn_trace_line(
        &mock,
        &mut pm,
        v(0.0, 0.0, 0.0),
        v(1.0, 0.0, 0.0),
        PM_TRACELINE_ANYVISIBLE,
        0,
        -1,
    );
    assert_eq!(*mock.trace_usehulls.borrow(), vec![2, 0]);
    assert_eq!(*mock.trace_ent_lens.borrow(), vec![1, 2]);
    // unmatched flags: default trace (deviation from stale static in C)
    let tr = pfn_trace_line(
        &mock,
        &mut pm,
        v(0.0, 0.0, 0.0),
        v(1.0, 0.0, 0.0),
        99,
        1,
        -1,
    );
    assert_eq!(tr.fraction, 0.0);
    assert_eq!(pm.usehull, 1);
}

#[test]
fn clip_to_entity_no_dll_clears_allsolid() {
    let mut tr = PmTrace {
        allsolid: true,
        ..Default::default()
    };
    cl_clip_pmove_to_entity(
        None,
        &PhysEnt::default(),
        v(0.0, 0.0, 0.0),
        v(-1.0, -1.0, -1.0),
        v(1.0, 1.0, 1.0),
        v(2.0, 0.0, 0.0),
        &mut tr,
    );
    assert!(!tr.allsolid);
}

#[test]
fn particle_and_stuck_touch() {
    let p = pfn_particle(
        || {
            Some(Particle {
                die: 1.5,
                ..Default::default()
            })
        },
        Some(v(1.0, 2.0, 3.0)),
        7,
        0.5,
        3,
        -4,
    )
    .unwrap();
    assert_eq!(p.die, 2.0);
    assert_eq!(p.color, 7);
    assert_eq!(p.ptype, PT_STATIC);
    assert_eq!(p.vel, v(0.0, 0.0, -12.0));
    assert!(pfn_particle(|| Some(Particle::default()), None, 0, 1.0, 1, 1).is_none());
    assert!(pfn_particle(|| None, Some(v(0.0, 0.0, 0.0)), 0, 1.0, 1, 1).is_none());

    let mut pm = PlayerMove::default();
    pm.velocity = v(10.0, 0.0, 0.0);
    let mut tr = PmTrace::default();
    pfn_stuck_touch(&mut pm, 5, &mut tr);
    assert_eq!(tr.ent, 5);
    assert_eq!(tr.deltavelocity, v(10.0, 0.0, 0.0));
    pfn_stuck_touch(&mut pm, 5, &mut tr); // dedup
    assert_eq!(pm.touchindex.len(), 1);
    pfn_stuck_touch(&mut pm, 6, &mut tr);
    assert_eq!(pm.touchindex.len(), 2);
}

#[test]
fn check_moving_ground_momentum() {
    let mut cd = ClientData {
        velocity: v(0.0, 0.0, 0.0),
        flags: 0,
        ..Default::default()
    };
    let mut st = EntityState {
        basevelocity: v(10.0, 0.0, 0.0),
        ..Default::default()
    };
    pm_check_moving_ground(&mut cd, &mut st, 0.1); // factor 1.05
    approx(cd.velocity, v(10.5, 0.0, 0.0));
    assert_eq!(st.basevelocity, Vec3::ZERO);
    // flag set: basevelocity not applied, flag cleared
    cd.flags = FL_BASEVELOCITY;
    st.basevelocity = v(10.0, 0.0, 0.0);
    pm_check_moving_ground(&mut cd, &mut st, 0.1);
    approx(cd.velocity, v(10.5, 0.0, 0.0));
    assert_eq!(cd.flags & FL_BASEVELOCITY, 0);
    assert_eq!(st.basevelocity, v(10.0, 0.0, 0.0));
}

#[test]
fn setup_finish_roundtrip_duck_water() {
    let mut from = LocalState::default();
    from.playerstate.number = 3;
    from.playerstate.origin = v(1.0, 2.0, 3.0);
    from.playerstate.angles = v(0.0, 90.0, 0.0);
    from.playerstate.basevelocity = v(5.0, 0.0, 0.0);
    from.playerstate.usehull = 1;
    from.playerstate.onground = 4;
    from.client.velocity = v(10.0, 20.0, 30.0);
    from.client.view_ofs = v(0.0, 0.0, 12.0);
    from.client.fl_duck_time = 123;
    from.client.b_in_duck = 1;
    from.client.fl_swim_time = 7;
    from.client.waterjumptime = 9;
    from.client.waterlevel = 2;
    from.client.watertype = CONTENTS_WATER;
    from.client.flags = FL_ONGROUND;
    from.client.health = 100.0;
    from.client.physinfo[0] = b'a';
    from.client.physinfo[1] = b'b';
    let ucmd = UserCmd {
        msec: 50,
        ..Default::default()
    };
    let mut pm = PlayerMove::default();
    cl_setup_pmove(
        &mut pm,
        &from,
        &ucmd,
        false,
        2.5,
        SetupParams {
            maxclients: 1,
            maxspeed: 270.0,
        },
    );
    assert_eq!(pm.player_index, 2);
    assert!(!pm.multiplayer);
    assert_eq!(pm.time, 2500.0);
    assert_eq!(pm.frametime, 0.05);
    assert!(pm.b_in_duck);
    assert_eq!(pm.fl_duck_time, 123.0);
    assert_eq!(pm.waterlevel, 2);
    assert!(!pm.dead);
    assert_eq!(pm.maxspeed, 270.0);
    assert_eq!(pm.physinfo[0], b'a');
    assert_eq!(pm.physinfo[2], 0);
    // mutate like game physics would, then finish
    pm.origin = v(9.0, 9.0, 9.0);
    pm.fl_swim_time = 7.9;
    pm.waterjumptime = 3.2;
    pm.dead = true;
    let mut to = LocalState::default();
    cl_finish_pmove(&pm, &mut to);
    assert_eq!(to.playerstate.origin, v(9.0, 9.0, 9.0));
    assert_eq!(to.client.fl_swim_time, 7); // float->int trunc
    assert_eq!(to.client.waterjumptime, 3);
    assert_eq!(to.client.waterlevel, 2);
    assert_eq!(to.client.watertype, CONTENTS_WATER);
    assert_eq!(to.playerstate.onground, 4);
    // dead detection: health <= 0
    from.client.health = 0.0;
    cl_setup_pmove(&mut pm, &from, &ucmd, false, 0.0, SetupParams::default());
    assert!(pm.dead);
}

#[test]
fn run_usercmd_splits_over_50ms() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    pm.physents.push(PhysEnt {
        info: 42,
        ..Default::default()
    });
    pm.onground = 0;
    let from = LocalState::default();
    let mut to = LocalState::default();
    let u = UserCmd {
        msec: 100,
        forwardmove: 0.0,
        ..Default::default()
    };
    let mut time = 1.0f64;
    let mut lastground = -1;
    cl_run_usercmd(
        &mock,
        &mut pm,
        &mut lastground,
        &from,
        &mut to,
        &u,
        false,
        &mut time,
        7,
        SetupParams::default(),
    );
    // 100 -> 50 + 50: two player_move + two post_run_cmd, time += 0.1
    assert_eq!(mock.player_move_calls.get(), 2);
    assert_eq!(mock.post_calls.borrow().len(), 2);
    assert!((time - 1.1).abs() < 1e-9);
    assert_eq!(mock.post_calls.borrow()[0].1, 7);
    // 40ms: single step
    let mut time2 = 0.0;
    let u2 = UserCmd {
        msec: 40,
        ..Default::default()
    };
    cl_run_usercmd(
        &mock,
        &mut pm,
        &mut lastground,
        &from,
        &mut to,
        &u2,
        true,
        &mut time2,
        1,
        SetupParams::default(),
    );
    assert_eq!(mock.player_move_calls.get(), 3);
    assert!((time2 - 0.04).abs() < 1e-9);
    // fake usercmd: only post_run_cmd, same splitting
    let mut elapsed = 0.0;
    let before = mock.player_move_calls.get();
    cl_fake_usercmd(&mock, &from, &mut to, &u, false, &mut elapsed, 3);
    assert_eq!(mock.player_move_calls.get(), before);
    assert!((elapsed - 0.1).abs() < 1e-9);
}

#[test]
fn check_prediction_error_branches() {
    let mut origins = [Vec3::ZERO; 128];
    origins[5] = v(0.0, 0.0, 0.0);
    let mut err = v(1.0, 1.0, 1.0);
    let mut corr = 0.0f64;
    // not predicted
    let (o, m) = cl_check_prediction_error(
        false,
        5,
        v(1.0, 0.0, 0.0),
        &mut origins,
        &mut err,
        &mut corr,
        0.1,
        4,
        true,
        9,
        3000.0,
        0.016,
    );
    assert_eq!(o, PredictionError::NotPredicted);
    assert!(m.is_none());
    // len 1.0: corrected, logged (0.5 threshold), error stored, origin updated;
    // correction set (len>0.25 && maxclients>1)
    let (o, m) = cl_check_prediction_error(
        true,
        5,
        v(1.0, 0.0, 0.0),
        &mut origins,
        &mut err,
        &mut corr,
        0.1,
        4,
        true,
        9,
        3000.0,
        0.016,
    );
    assert_eq!(
        o,
        PredictionError::Corrected {
            len: 1.0,
            logged: true
        }
    );
    assert_eq!(m.as_deref(), Some("prediction error on 9: 1\n"));
    assert_eq!(err, v(1.0, 0.0, 0.0));
    assert_eq!(origins[5], v(1.0, 0.0, 0.0));
    assert_eq!(corr, 0.1);
    // len 100 -> teleport: error cleared, origin NOT updated
    let (o, _) = cl_check_prediction_error(
        true,
        5,
        v(101.0, 0.0, 0.0),
        &mut origins,
        &mut err,
        &mut corr,
        0.1,
        4,
        true,
        9,
        3000.0,
        0.016,
    );
    assert_eq!(o, PredictionError::Teleport);
    assert_eq!(err, Vec3::ZERO);
    assert_eq!(origins[5], v(1.0, 0.0, 0.0));
    // single player: no correction_time
    corr = 0.0;
    origins[5] = v(0.0, 0.0, 0.0);
    let _ = cl_check_prediction_error(
        true,
        5,
        v(1.0, 0.0, 0.0),
        &mut origins,
        &mut err,
        &mut corr,
        0.1,
        1,
        false,
        9,
        3000.0,
        0.016,
    );
    assert_eq!(corr, 0.0);
}

#[test]
fn prediction_helpers() {
    assert_eq!(calc_prediction_t(1.0, 1.0, 5.0), 0.0);
    assert!((calc_prediction_t(0.0, 10.0, 5.0) - 0.5).abs() < 1e-6);
    assert_eq!(calc_prediction_t(0.0, 10.0, 99.0), 1.0); // bound
    assert_eq!(calc_prediction_t(0.0, 10.0, -3.0), 0.0);

    let mut from = LocalState::default();
    let mut to = LocalState::default();
    from.playerstate.origin = v(0.0, 0.0, 0.0);
    from.client.velocity = v(0.0, 0.0, 0.0);
    from.client.view_ofs = v(0.0, 0.0, 10.0);
    to.playerstate.origin = v(100.0, 0.0, 0.0);
    to.client.velocity = v(10.0, 0.0, 0.0);
    to.client.view_ofs = v(0.0, 0.0, 20.0);
    to.client.waterlevel = 1;
    to.playerstate.usehull = 0;
    from.playerstate.usehull = 0;
    let mut pred = PredictedState::default();
    interpolate_predicted(&from, &to, &mut pred, 0.5);
    approx(pred.origin, v(50.0, 0.0, 0.0));
    approx(predder(&pred), v(5.0, 0.0, 0.0));
    assert_eq!(pred.viewofs.z, 15.0);
    assert_eq!(pred.waterlevel, 1);
    // >128 snap on any axis
    to.playerstate.origin = v(129.0, 0.0, 0.0);
    interpolate_predicted(&from, &to, &mut pred, 0.5);
    approx(pred.origin, v(129.0, 0.0, 0.0));
    // hull change: viewofs copied, not lerped
    to.playerstate.origin = v(10.0, 0.0, 0.0);
    to.playerstate.usehull = 1;
    interpolate_predicted(&from, &to, &mut pred, 0.5);
    assert_eq!(pred.viewofs.z, 20.0);
    assert_eq!(pred.usehull, 1);
}
fn predder(p: &PredictedState) -> Vec3 {
    p.velocity
}

#[test]
fn onground_and_correction() {
    let mut pred = PredictedState {
        lastground: 3,
        correction_time: 0.5,
        ..Default::default()
    };
    let mut to = LocalState::default();
    to.client.flags = FL_ONGROUND;
    // xy movement of ground ent -> moving=1, correction cleared
    update_predicted_onground(&mut pred, &to, Some((v(10.0, 0.0, 5.0), v(0.0, 0.0, 99.0))));
    assert_eq!(pred.onground, 3);
    assert_eq!(pred.moving, 1);
    assert_eq!(pred.correction_time, 0.0);
    // z-only move: 2D delta null -> not moving (z-delta disabled in C)
    pred.correction_time = 0.5;
    update_predicted_onground(&mut pred, &to, Some((v(0.0, 0.0, 10.0), v(0.0, 0.0, 0.0))));
    assert_eq!(pred.moving, 0);
    assert_eq!(pred.correction_time, 0.5);
    // airborne
    to.client.flags = 0;
    update_predicted_onground(&mut pred, &to, None);
    assert_eq!(pred.onground, -1);

    // correction smoothing: corr .1 of .1 -> d=0? corr=bound(0,.1-.05,.1)=.05, d=1-.5=.5
    let mut pred2 = PredictedState {
        origin: v(10.0, 0.0, 0.0),
        lastorigin: v(0.0, 0.0, 0.0),
        correction_time: 0.1,
        ..Default::default()
    };
    let eff = apply_correction_smoothing(&mut pred2, 0.05, false, 0.1);
    assert_eq!(eff, 0.1);
    approx(pred2.origin, v(5.0, 0.0, 0.0));
    // smoothtime<=0 inside branch -> effective 0.1
    let mut pred3 = PredictedState {
        origin: v(10.0, 0.0, 0.0),
        lastorigin: v(0.0, 0.0, 0.0),
        correction_time: 0.1,
        ..Default::default()
    };
    assert_eq!(
        apply_correction_smoothing(&mut pred3, 0.05, false, -1.0),
        0.1
    );
    // nosmooth on: untouched
    let mut pred4 = PredictedState {
        origin: v(10.0, 0.0, 0.0),
        lastorigin: v(0.0, 0.0, 0.0),
        correction_time: 0.1,
        ..Default::default()
    };
    apply_correction_smoothing(&mut pred4, 0.05, true, 0.1);
    assert_eq!(pred4.origin, v(10.0, 0.0, 0.0));
}

#[test]
fn trace_model_unrotated_and_rotated() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    let mut pe = PhysEnt {
        solid: SOLID_BSP,
        ..Default::default()
    };
    let tr = pfn_trace_model(&mock, &mut pm, &pe, v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0));
    assert_eq!(tr.fraction, 0.5);
    approx(tr.endpos, v(5.0, 0.0, 0.0));
    assert_eq!(tr.plane_normal, v(0.0, 0.0, 1.0));
    assert_eq!(tr.plane_dist, 5.0);
    assert_eq!(pm.usehull, 0); // restored

    // rotated BSP: plane goes through TransformPositivePlane (yaw 90)
    pe.angles = v(0.0, 90.0, 0.0);
    let tr2 = pfn_trace_model(&mock, &mut pm, &pe, v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0));
    approx(tr2.endpos, v(5.0, 0.0, 0.0)); // endpos is world-space lerp either way
    approx(tr2.plane_normal, v(0.0, 0.0, 1.0)); // z-normal invariant under yaw
}

#[test]
fn sound_and_event_gating() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    pm.runfuncs = false;
    pfn_play_sound(&mock, &pm, 0, "x.wav", 1.0, 1.0, 0, 100);
    assert_eq!(mock.sound_calls.get(), 0);
    pm.runfuncs = true;
    pfn_play_sound(&mock, &pm, 0, "x.wav", 1.0, 1.0, 0, 100);
    assert_eq!(mock.sound_calls.get(), 1);

    // playback: missing entity -> no call; present -> call
    pfn_playback_event_full(
        &mock,
        &|_| None,
        0,
        0,
        1,
        0.0,
        v(0.0, 0.0, 0.0),
        v(0.0, 0.0, 0.0),
        0.0,
        0.0,
        0,
        0,
        0,
        0,
    );
    assert_eq!(mock.event_calls.get(), 0);
    pfn_playback_event_full(
        &mock,
        &|_| Some(ClEntity::default()),
        0,
        0,
        1,
        0.0,
        v(0.0, 0.0, 0.0),
        v(0.0, 0.0, 0.0),
        0.0,
        0.0,
        0,
        0,
        0,
        0,
    );
    assert_eq!(mock.event_calls.get(), 1);
}

#[test]
fn texture_surface_bounds() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    pm.physents.push(PhysEnt::default());
    assert_eq!(
        pfn_trace_texture(&mock, &pm, 0, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)).as_deref(),
        Some("*1")
    );
    assert!(pfn_trace_texture(&mock, &pm, 1, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)).is_none());
    assert!(pfn_trace_texture(&mock, &pm, -1, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)).is_none());
    // surface default is None; bounds check alone must return None first
    assert!(pfn_trace_surface(&mock, &pm, 5, v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)).is_none());
}

#[test]
fn init_client_move_hull_enum() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    let mut mins = [Vec3::ZERO; 4];
    let mut maxs = [Vec3::ZERO; 4];
    let logs = cl_init_client_move(
        &mock,
        &mut pm,
        &mut mins,
        &mut maxs,
        &MoveVars {
            maxspeed: 270.0,
            maxvelocity: 2000.0,
        },
    );
    assert!(!pm.server);
    assert!(!pm.runfuncs);
    assert_eq!(pm.movevars.unwrap().maxspeed, 270.0);
    assert_eq!(mins[1], v(-16.0, -16.0, -36.0));
    assert_eq!(pm.player_mins[1], v(-16.0, -16.0, -36.0));
    assert_eq!(logs.len(), 1);
    assert!(logs[0].starts_with("CL: hull1"));
    assert!(mock.init_called.get());
}

#[test]
fn set_solid_entities_world_first() {
    let mut pm = PlayerMove::default();
    pm.physents.push(PhysEnt::default());
    // not initialized -> early return, counts untouched
    cl_set_solid_entities(&mut pm, false, None, None, true, true, |_| {});
    assert_eq!(pm.physents.len(), 1);
    // initialized, active+valid: world copied to phys+vis, add_links runs
    let w = ent(0, SOLID_BSP, 0);
    cl_set_solid_entities(
        &mut pm,
        true,
        Some(&w),
        Some(&brush_model()),
        true,
        true,
        |p| {
            p.physents.push(PhysEnt {
                info: 77,
                ..Default::default()
            });
        },
    );
    assert_eq!(pm.num_physent(), 2);
    assert_eq!(pm.num_visent(), 1);
    assert_eq!(pm.physents[0].info, 0);
    assert_eq!(pm.physents[1].info, 77);
    // inactive: add_links not called
    cl_set_solid_entities(
        &mut pm,
        true,
        Some(&w),
        Some(&brush_model()),
        false,
        true,
        |p| {
            p.physents.push(PhysEnt::default());
        },
    );
    assert_eq!(pm.num_physent(), 1);
}

#[test]
fn prediction_loop_runs_commands() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    let mut predict: Vec<LocalState> = (0..128).map(|_| LocalState::default()).collect();
    predict[0].playerstate.origin = v(0.0, 0.0, 0.0);
    let mut commands: Vec<RunCmd> = (0..128)
        .map(|_| RunCmd {
            cmd: UserCmd {
                msec: 10,
                ..Default::default()
            },
            processedfuncs: false,
            senttime: 0.0,
        })
        .collect();
    let mut origins = [Vec3::ZERO; 128];
    let mut lastground = -1;
    // ack=0, outgoing=3 -> frames 1,2 run; frame 3 has current>=outgoing
    let res = run_prediction_loop(
        &mock,
        &mut pm,
        &mut lastground,
        &mut predict,
        &mut commands,
        0,
        3,
        0,
        0.0,
        &mut origins,
        SetupParams::default(),
    );
    assert_eq!(mock.player_move_calls.get(), 2);
    assert_eq!(res, Some((1, 2))); // (prev from-slot, last to-slot)
    assert!(commands[1].processedfuncs);
    assert!(commands[2].processedfuncs);
    assert!(!commands[3].processedfuncs);
}

// ---- PM RUN: собранный cl_predict_movement (состояние параметром) ----

fn predict_state() -> PredictMovementState {
    let mut s = PredictMovementState::default();
    s.active = true;
    s.predict_enabled = true;
    s.local_weapons = true;
    s.is_predicted = true;
    s.frame.playerstate.origin = v(0.0, 0.0, 0.0);
    s.frame.client.origin = v(0.0, 0.0, 0.0);
    s.maxclients = 4;
    s
}

#[test]
fn predict_movement_predicted_branch_interpolates() {
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    let mut s = predict_state();
    s.ack = 0;
    s.outgoing_command = 3; // кадры 1,2
    s.realtime = 0.025;
    for i in 1..=3usize {
        s.commands[i] = RunCmd {
            cmd: UserCmd {
                msec: 10,
                forwardmove: 100.0,
                ..Default::default()
            },
            processedfuncs: false,
            senttime: (i as f64) * 0.01,
        };
    }
    // Mock::player_move: origin.x += forwardmove*frametime (100*0.01=1 за шаг);
    // predict[1].x=1, predict[2].x=2; t между senttime[2]=.02 и [3]=.03 при
    // realtime .025 -> 0.5 -> predicted.x = 1.5
    let res = cl_predict_movement(&mock, &mut pm, &mut s, SetupParams::default());
    assert_eq!(res, Some((1, 2)));
    assert_eq!(mock.player_move_calls.get(), 2);
    assert_eq!(mock.solid_entities_calls.get(), 1);
    assert_eq!(mock.solid_players_calls.get(), 1);
    assert_eq!(mock.ideal_pitch_calls.get(), 1);
    approx(s.predicted.origin, v(1.5, 0.0, 0.0));
    assert_eq!(s.predicted.lastorigin, s.predicted.origin);
    assert_eq!(s.predicted.onground, -1); // Mock флаги не ставит
    assert!(s.commands[1].processedfuncs && s.commands[2].processedfuncs);
    // trailing CL_CheckPredictionError: server origin == origins[ack slot]
    assert_eq!(
        s.last_prediction_error,
        Some(PredictionError::Corrected {
            len: 0.0,
            logged: false
        })
    );
}

#[test]
fn predict_movement_fake_and_unpredicted_branches() {
    // fake cl_lw: predict выключен, local_weapons включён
    let mock = Mock::new();
    let mut pm = PlayerMove::default();
    let mut s = predict_state();
    s.predict_enabled = false;
    s.frame.client.origin = v(7.0, 0.0, 0.0);
    s.frame.client.velocity = v(1.0, 0.0, 0.0);
    s.frame.playerstate.usehull = 2;
    s.outgoing_command = 2;
    s.commands[1] = RunCmd {
        cmd: UserCmd {
            msec: 10,
            forwardmove: 100.0,
            ..Default::default()
        },
        processedfuncs: false,
        senttime: 0.01,
    };
    let res = cl_predict_movement(&mock, &mut pm, &mut s, SetupParams::default());
    assert_eq!(res, Some((0, 1)));
    assert_eq!(mock.player_move_calls.get(), 1);
    // predicted берётся из frame client напрямую (без интерполяции)
    assert_eq!(s.predicted.origin, v(7.0, 0.0, 0.0));
    assert_eq!(s.predicted.velocity, v(1.0, 0.0, 0.0));
    assert_eq!(s.predicted.usehull, s.predict[1].playerstate.usehull);
    assert_eq!(s.predicted.onground, -1);
    assert_eq!(s.predicted.correction_time, 0.0);
    assert_eq!(mock.ideal_pitch_calls.get(), 0);
    assert!(s.last_prediction_error.is_none());

    // unpredicted: один PostRunCmd по frame-копиям, без player_move-цикла
    let mock2 = Mock::new();
    let mut pm2 = PlayerMove::default();
    let mut s2 = predict_state();
    s2.is_predicted = false;
    s2.frame.client.origin = v(3.0, 0.0, 0.0);
    s2.frame.playerstate.usehull = 2;
    s2.refdef_cmd = Some(UserCmd {
        msec: 10,
        ..Default::default()
    });
    s2.cl_time = 5.0;
    s2.last_outgoing_command = 42;
    let res2 = cl_predict_movement(&mock2, &mut pm2, &mut s2, SetupParams::default());
    assert_eq!(res2, None);
    assert_eq!(mock2.player_move_calls.get(), 0);
    assert_eq!(mock2.post_calls.borrow().len(), 1);
    assert_eq!(mock2.post_calls.borrow()[0], (5.0, 42, false)); // runfuncs = !predict_enabled(false)
    assert_eq!(s2.predicted.origin, v(3.0, 0.0, 0.0));
    assert_eq!(s2.predicted.usehull, 2);
    assert_eq!(s2.predicted.onground, -1);

    // неактивный клиент: ничего не гоняется
    let mock3 = Mock::new();
    let mut pm3 = PlayerMove::default();
    let mut s3 = predict_state();
    s3.active = false;
    assert_eq!(
        cl_predict_movement(&mock3, &mut pm3, &mut s3, SetupParams::default()),
        None
    );
    assert_eq!(mock3.player_move_calls.get(), 0);
    assert_eq!(mock3.solid_entities_calls.get(), 0);
}

// Движок-stand-in для DLL pfnPlayerMove над плоским полом (центр на z=36):
// гравитация в воздухе, движение вперёд по forwardmove (yaw 0), прыжок с
// земли. Реальный клиентский шаг — player_move реализация интегратора
// (тот же алгоритм, что серверный pm_move_step в W1-B049).
#[derive(Default)]
struct FlatEngine {
    solids: Cell<i32>,
}
impl PmoveEngine for FlatEngine {
    fn set_solid_entities(&self, _pmove: &mut PlayerMove) {
        self.solids.set(self.solids.get() + 1);
    }
    fn player_move(&self, pm: &mut PlayerMove, _server: bool) {
        let dt = pm.frametime;
        if dt <= 0.0 {
            return;
        }
        let ground = pm.onground >= 0;
        if ground {
            let target = pm.cmd.forwardmove.clamp(-320.0, 320.0);
            let rate = 3200.0 * dt;
            pm.velocity.x += (target - pm.velocity.x).clamp(-rate, rate);
            if pm.cmd.buttons & 2 != 0 {
                pm.velocity.z = 270.0;
            }
        } else {
            pm.velocity.z -= 800.0 * dt;
            let target = pm.cmd.forwardmove.clamp(-30.0, 30.0);
            let rate = 480.0 * dt;
            pm.velocity.x += (target - pm.velocity.x).clamp(-rate, rate);
        }
        pm.origin.x += pm.velocity.x * dt;
        pm.origin.y += pm.velocity.y * dt;
        pm.origin.z += pm.velocity.z * dt;
        if pm.origin.z <= 36.0 {
            pm.origin.z = 36.0;
            if pm.velocity.z < 0.0 {
                pm.velocity.z = 0.0;
            }
            pm.onground = 0;
            pm.flags |= FL_ONGROUND;
        } else {
            pm.onground = -1;
            pm.flags &= !FL_ONGROUND;
        }
    }
}

fn flat_predict_state(
    origin: Vec3,
    onground: i32,
    cmds: &[(u8, f32, u16)],
    realtime: f32,
) -> PredictMovementState {
    let mut s = predict_state();
    s.frame.playerstate.origin = origin;
    s.frame.playerstate.onground = onground;
    s.frame.client.origin = origin;
    if onground >= 0 {
        s.frame.client.flags = FL_ONGROUND;
    }
    s.predicted.origins[0] = origin; // без teleport-ветки в CheckPredictionError
    s.ack = 0;
    s.outgoing_command = cmds.len() as i32 + 1;
    s.realtime = realtime;
    for (i, &(msec, fwd, buttons)) in cmds.iter().enumerate() {
        s.commands[i + 1] = RunCmd {
            cmd: UserCmd {
                msec,
                forwardmove: fwd,
                buttons,
                ..Default::default()
            },
            processedfuncs: false,
            senttime: ((i + 1) as f64) * (msec as f64) * 0.001,
        };
    }
    // слот t1 за последней командой (senttime для calc_prediction_t)
    let n = cmds.len() + 1;
    s.commands[n] = RunCmd {
        senttime: (n as f64) * 0.016,
        ..Default::default()
    };
    s
}

#[test]
fn predict_movement_flat_floor_forward_gravity_jump() {
    let eng = FlatEngine::default();
    // падение с z=100 на плоский пол: гравитация садит на центр z=36
    let mut pm = PlayerMove::default();
    let cmds: Vec<(u8, f32, u16)> = (0..80).map(|_| (16, 0.0, 0)).collect();
    let mut s = flat_predict_state(v(0.0, 0.0, 100.0), -1, &cmds, 1.288);
    let res = cl_predict_movement(&eng, &mut pm, &mut s, SetupParams::default());
    assert!(res.is_some());
    assert_eq!(eng.solids.get(), 1);
    assert!(
        (s.predicted.origin.z - 36.0).abs() < 1e-3,
        "predicted {:?}",
        s.predicted.origin
    );
    assert_eq!(s.predicted.velocity.z, 0.0);
    assert_eq!(s.predicted.onground, 0);
    assert_eq!(s.predicted.lastground, 0);

    // вперёд с земли: FlatEngine приближает vx к 320, predicted.x растёт
    let mut pm2 = PlayerMove::default();
    let cmds2: Vec<(u8, f32, u16)> = (0..30).map(|_| (16, 320.0, 0)).collect();
    let mut s2 = flat_predict_state(v(0.0, 0.0, 36.0), 0, &cmds2, 0.496);
    let _ = cl_predict_movement(&eng, &mut pm2, &mut s2, SetupParams::default());
    assert!(
        s2.predicted.origin.x > 20.0,
        "predicted x={}",
        s2.predicted.origin.x
    );
    assert!((s2.predicted.origin.z - 36.0).abs() < 1e-3);
    assert_eq!(s2.predicted.onground, 0);

    // прыжок с земли: первый cmd с IN_JUMP, дальше инерция вверх
    let mut pm3 = PlayerMove::default();
    let mut cmds3: Vec<(u8, f32, u16)> = (0..10).map(|_| (16, 0.0, 0)).collect();
    cmds3[0].2 = 2; // IN_JUMP
    let mut s3 = flat_predict_state(v(0.0, 0.0, 36.0), 0, &cmds3, 0.176);
    let _ = cl_predict_movement(&eng, &mut pm3, &mut s3, SetupParams::default());
    assert!(
        s3.predicted.origin.z > 40.0,
        "predicted z={}",
        s3.predicted.origin.z
    );
    assert!(
        s3.predicted.velocity.z > 0.0,
        "vz={}",
        s3.predicted.velocity.z
    );
    assert_eq!(s3.predicted.onground, -1);
}
