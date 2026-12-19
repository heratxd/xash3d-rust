use w1_b049::*;

// ---- фейковый мир ----
#[derive(Default)]
struct FakeWorld {
    contents_z0_water: bool,
}
impl PmoveWorld for FakeWorld {
    fn model_info(&self, modelindex: i32) -> Option<ModelInfo> {
        match modelindex {
            1 => Some(ModelInfo {
                kind: ModelKind::Brush,
                flags: 0,
            }),
            2 => Some(ModelInfo {
                kind: ModelKind::Studio,
                flags: STUDIO_TRACE_HITBOX,
            }),
            3 => Some(ModelInfo {
                kind: ModelKind::Studio,
                flags: 0,
            }),
            0 => Some(ModelInfo {
                kind: ModelKind::Brush,
                flags: 0,
            }),
            _ => None,
        }
    }
    fn true_point_contents(&self, p: Vec3) -> i32 {
        if self.contents_z0_water && p[2] < 0.0 {
            CONTENTS_CURRENT_DOWN
        } else if p[2] < -100.0 {
            CONTENTS_SOLID
        } else {
            CONTENTS_EMPTY
        }
    }
    fn hull_point_contents(&self, _h: i32, _n: i32, p: Vec3) -> i32 {
        self.true_point_contents(p)
    }
    fn player_trace_ext(
        &self,
        _pm: &PlayerMove,
        start: Vec3,
        end: Vec3,
        _flags: i32,
        ents: &[PhysEnt],
        ignore: i32,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let _ = ignore;
        PmTrace {
            fraction: 0.5,
            endpos: vec_lerp(start, 0.5, end),
            ent: ents.len() as i32,
            ..Default::default()
        }
    }
    fn test_player_position(
        &self,
        _pm: &PlayerMove,
        pos: Vec3,
        _f: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> (i32, PmTrace) {
        (
            0,
            PmTrace {
                fraction: 1.0,
                endpos: pos,
                ..Default::default()
            },
        )
    }
    fn hull_for_bsp(&self, pe: &PhysEnt, usehull: i32) -> (i32, Vec3) {
        assert_eq!(usehull, 2, "trace_model обязан выставить usehull=2");
        (7, pe.origin)
    }
    fn recursive_hull_check(&self, _hull: i32, start: Vec3, end: Vec3) -> Trace {
        // локальный трейс: половинный fraction, нормаль +Z мира энтити
        Trace {
            fraction: 0.25,
            endpos: vec_lerp(start, 0.25, end),
            plane: PmPlane {
                normal: [0.0, 0.0, 1.0],
                dist: 5.0,
            },
            ..Default::default()
        }
    }
    fn trace_texture(&self, _pe: &PhysEnt, _s: Vec3, _e: Vec3) -> Option<String> {
        Some("brick".to_string())
    }
    fn trace_surface(&self, _pe: &PhysEnt, _s: Vec3, _e: Vec3) -> Option<i32> {
        Some(42)
    }
}

// ---- фейковый хост ----
#[derive(Default)]
struct FakeHost {
    events: Vec<String>,
    pm_moves: usize,
    impacts: Vec<(usize, Vec3)>,
    sounds: Vec<(usize, bool)>,
    dedicated: bool,
}
impl PmoveHost for FakeHost {
    fn pm_init(&mut self, pm: &mut PlayerMove) {
        self.events.push("pm_init".into());
        pm.server = true;
    }
    fn pm_move(&mut self, pm: &mut PlayerMove, _server: bool) {
        self.pm_moves += 1;
        let ft = pm.cmd.msec as f32 * 0.001;
        // детерминированное движение: origin += velocity*ft; целимся в physent 1
        pm.origin = vec_ma(pm.origin, ft, pm.velocity);
        pm.onground = 0;
        let mut tr = PmTrace {
            fraction: 0.5,
            hitgroup: 3,
            ..Default::default()
        };
        let _ = stuck_touch(pm, 1, &tr);
        tr.ent = 1;
        let _ = stuck_touch(pm, 1, &tr); // дубль — игнорируется
    }
    fn cmd_start(&mut self, _e: usize, _c: &UserCmd, _s: i32) {
        self.events.push("cmd_start".into());
    }
    fn cmd_end(&mut self, _e: usize) {
        self.events.push("cmd_end".into());
    }
    fn player_pre_think(&mut self, _e: usize) {
        self.events.push("pre".into());
    }
    fn player_post_think(&mut self, _e: usize) {
        self.events.push("post".into());
    }
    fn player_run_think(&mut self, _e: usize, _f: f64, _t: f64) {
        self.events.push("run_think".into());
    }
    fn update_base_velocity(&mut self, _e: usize) {
        self.events.push("ubv".into());
    }
    fn link_edict(&mut self, e: usize, touch: bool) {
        self.events.push(format!("link{}:{}", e, touch));
    }
    fn impact(&mut self, touch: usize, _c: usize, tr: &Trace) {
        self.impacts.push((touch, tr.endpos));
        self.events.push(format!("impact{}", touch));
    }
    fn set_min_max_size(&mut self, _e: usize, _mi: Vec3, _ma: Vec3) {
        self.events.push("minmax".into());
    }
    fn start_sound_ex(
        &mut self,
        e: usize,
        _ch: i32,
        _s: &str,
        _v: f32,
        _a: f32,
        _f: i32,
        _p: i32,
        excl: bool,
    ) {
        self.sounds.push((e, excl));
    }
    fn playback_event_full(
        &mut self,
        flags: i32,
        e: usize,
        _ei: u16,
        _d: f32,
        _o: Vec3,
        _a: Vec3,
        _f1: f32,
        _f2: f32,
        _i1: i32,
        _i2: i32,
        _b1: i32,
        _b2: i32,
    ) {
        self.events.push(format!("event{}:{}", e, flags));
    }
    fn refresh_userinfo(&mut self) {
        self.events.push("refresh".into());
    }
    fn allow_lag_compensation(&self) -> bool {
        true
    }
    fn is_dedicated(&self) -> bool {
        self.dedicated
    }
    fn particle(&mut self, o: Vec3, _c: i32, _l: f32, _z: i32, _zv: i32) {
        self.events.push(format!("particle{:?}", o));
    }
    fn cvar_set_float(&mut self, n: &str, v: f32) {
        self.events.push(format!("cvar{}={}", n, v));
    }
    fn setup_hulls(&mut self, mins: &mut [Vec3; MAX_MAP_HULLS], maxs: &mut [Vec3; MAX_MAP_HULLS]) {
        mins[0] = [-16.0, -16.0, -36.0];
        maxs[0] = [16.0, 16.0, 36.0];
        mins[1] = [-16.0, -16.0, -18.0];
        maxs[1] = [16.0, 16.0, 18.0];
    }
    fn get_hull_bounds(&self, i: usize) -> Option<(Vec3, Vec3)> {
        if i == 0 {
            Some(([-32.0; 3], [32.0; 3]))
        } else {
            None
        }
    }
}

fn edict(v: EntVars, classname: &str) -> Edict {
    let mut e = Edict::new(v);
    e.classname_str = classname.to_string();
    e
}

fn engine(maxclients: usize) -> SvPmove<FakeWorld, FakeHost> {
    SvPmove::new(FakeWorld::default(), FakeHost::default(), maxclients)
}

#[test]
fn pure_helpers() {
    assert_eq!(bound_f32(0.0, 200.0, 1.0), 1.0);
    assert_eq!(bound_i32(-128, 9999, 127), 127);
    assert!(bounds_intersect([0.0; 3], [1.0; 3], [1.0; 3], [2.0; 3])); // касание включительно
    assert!(!bounds_intersect([0.0; 3], [1.0; 3], [2.0; 3], [3.0; 3]));
    assert_eq!(point_contents_map(CONTENTS_CURRENT_DOWN), CONTENTS_WATER);
    assert_eq!(point_contents_map(CONTENTS_CURRENT_0), CONTENTS_WATER);
    assert_eq!(point_contents_map(CONTENTS_SOLID), CONTENTS_SOLID);
    assert_eq!(particle_zvel_byte(1, 1), 16);
    assert_eq!(particle_zvel_byte(100, 100), 127);
    assert_eq!(particle_life_byte(4.0), 32);
    assert_eq!(particle_life_byte(100.0), 255);
    assert!(unlag_check_teleport([0.0; 3], [129.0, 0.0, 0.0]));
    assert!(!unlag_check_teleport([0.0; 3], [128.0, 0.0, 0.0]));
}

#[test]
fn convert_pm_trace_drops_deltavelocity() {
    let pm = PmTrace {
        allsolid: true,
        fraction: 0.3,
        endpos: [1.0, 2.0, 3.0],
        plane: PmPlane {
            normal: [0.0, 1.0, 0.0],
            dist: 7.0,
        },
        ent: 5,
        deltavelocity: [9.0; 3],
        hitgroup: 11,
        ..Default::default()
    };
    let tr = sv_convert_pm_trace(&pm, Some(42));
    assert!(tr.allsolid);
    assert_eq!(tr.fraction, 0.3);
    assert_eq!(tr.plane.dist, 7.0);
    assert_eq!(tr.ent, Some(42));
    assert_eq!(tr.hitgroup, 11);
}

#[test]
fn copy_edict_variants() {
    let sv = engine(2);
    // world: SOLID_BSP + brush model
    let w = edict(
        EntVars {
            modelindex: 1,
            solid: SOLID_BSP,
            origin: [1.0; 3],
            ..Default::default()
        },
        "worldspawn",
    );
    let mut pe = PhysEnt::default();
    assert!(sv.copy_edict_to_phys_ent(&mut pe, 0, &w, &w.classname_str));
    assert_eq!(pe.model.unwrap().kind, ModelKind::Brush);
    assert_eq!(pe.mins, [0.0; 3]);
    assert_eq!(name_str(&pe.name), "worldspawn");

    // studio hitbox bbox
    let st = edict(
        EntVars {
            modelindex: 2,
            solid: SOLID_BBOX,
            mins: [-1.0; 3],
            maxs: [1.0; 3],
            ..Default::default()
        },
        "monster",
    );
    assert!(sv.copy_edict_to_phys_ent(&mut pe, 7, &st, "monster"));
    assert_eq!(pe.studiomodel.unwrap().kind, ModelKind::Studio);
    assert_eq!(pe.mins, [-1.0; 3]);

    // bad model index -> false, pe не тронут по info
    let bad = edict(
        EntVars {
            modelindex: 99,
            solid: SOLID_BBOX,
            ..Default::default()
        },
        "x",
    );
    let before = pe.info;
    assert!(!sv.copy_edict_to_phys_ent(&mut pe, 8, &bad, "x"));
    assert_eq!(pe.info, before);

    // player naming
    let pl = edict(
        EntVars {
            modelindex: 1,
            solid: SOLID_BBOX,
            flags: FL_CLIENT,
            takedamage: 2.9,
            ..Default::default()
        },
        "player",
    );
    assert!(sv.copy_edict_to_phys_ent(&mut pe, 1, &pl, "player"));
    assert_eq!(name_str(&pe.name), "player");
    assert_eq!(pe.player, 1);
    assert_eq!(pe.takedamage, 2); // float->int trunc как в C
}

#[test]
fn point_contents_mapping() {
    let mut sv = engine(1);
    sv.world.contents_z0_water = true;
    let (c, t) = sv.pfn_point_contents([0.0, 0.0, -5.0]);
    assert_eq!(t, CONTENTS_CURRENT_DOWN);
    assert_eq!(c, CONTENTS_WATER);
    let (c, t) = sv.pfn_point_contents([0.0, 0.0, 5.0]);
    assert_eq!((c, t), (CONTENTS_EMPTY, CONTENTS_EMPTY));
}

#[test]
fn trace_line_save_restore_and_cache() {
    let mut sv = engine(1);
    sv.edicts = vec![edict(
        EntVars {
            modelindex: 1,
            ..Default::default()
        },
        "worldspawn",
    )];
    sv.pmove.usehull = 5;
    sv.pmove.numphysent = 1;
    sv.pmove.numvisent = 1;
    let tr = sv.pfn_trace_line([0.0; 3], [10.0, 0.0, 0.0], PM_TRACELINE_PHYSENTSONLY, 2, -1);
    assert_eq!(tr.fraction, 0.5);
    assert_eq!(tr.endpos, [5.0, 0.0, 0.0]);
    assert_eq!(sv.pmove.usehull, 5, "usehull восстановлен");
    // неизвестный флаг: C возвращает static tr (предыдущий результат)
    let tr2 = sv.pfn_trace_line([0.0; 3], [10.0, 0.0, 0.0], 77, 0, -1);
    assert_eq!(tr2.endpos, [5.0, 0.0, 0.0]);
    // ground bounds
    assert_eq!(
        sv.pfn_trace_texture(0, [0.0; 3], [1.0; 3]).unwrap(),
        "brick"
    );
    assert!(sv.pfn_trace_texture(1, [0.0; 3], [1.0; 3]).is_none());
    assert_eq!(sv.pfn_trace_surface(-1, [0.0; 3], [1.0; 3]), None);
}

#[test]
fn trace_model_unrotated_and_rotated() {
    let mut sv = engine(1);
    sv.pmove.usehull = 1;
    // невращающийся: offset = pe.origin
    let pe = PhysEnt {
        solid: SOLID_BSP,
        origin: [10.0, 0.0, 0.0],
        ..Default::default()
    };
    let (frac, tr) = sv.pfn_trace_model(&pe, [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]);
    assert_eq!(frac, 0.25);
    // endpos = lerp(world start, frac, world end) = 12.5
    assert_eq!(tr.endpos, [12.5, 0.0, 0.0]);
    assert_eq!(tr.ent, None);
    assert_eq!(sv.pmove.usehull, 1);

    // вращающийся yaw=90: нормаль (0,0,1) локально должна остаться (0,0,1), dist+=offset.z(0)
    let pe2 = PhysEnt {
        solid: SOLID_BSP,
        origin: [0.0; 3],
        angles: [0.0, 90.0, 0.0],
        ..Default::default()
    };
    let (frac, tr) = sv.pfn_trace_model(&pe2, [0.0; 3], [0.0, 10.0, 0.0]);
    assert_eq!(frac, 0.25);
    assert!(
        (tr.plane.normal[2] - 1.0).abs() < 1e-5,
        "normal {:?}",
        tr.plane.normal
    );
    assert_eq!(tr.endpos, [0.0, 2.5, 0.0]);
}

#[test]
fn clear_and_stuck_touch() {
    let mut pm = PlayerMove::default();
    pm.velocity = [1.0, 2.0, 3.0];
    pm.numphysent = 3;
    let tr = PmTrace {
        ent: 9,
        ..Default::default()
    };
    assert!(stuck_touch(&mut pm, 4, &tr));
    assert_eq!(pm.touchindex[0].ent, 4);
    assert_eq!(pm.touchindex[0].deltavelocity, [1.0, 2.0, 3.0]);
    assert!(!stuck_touch(&mut pm, 4, &tr)); // дубль по ent
    assert_eq!(pm.numtouch, 1);
    pm.clear_phys_ents();
    assert_eq!(
        (pm.numtouch, pm.numphysent, pm.numvisent, pm.nummoveent),
        (0, 0, 0, 0)
    );
}

fn two_player_engine() -> SvPmove<FakeWorld, FakeHost> {
    let mut sv = engine(2);
    sv.config.unlag = 1;
    sv.config.maxclients = 2;
    // edict 0 world, 1 = client0, 2 = client1
    sv.edicts = vec![
        edict(
            EntVars {
                modelindex: 1,
                solid: SOLID_BSP,
                classname: 0,
                ..Default::default()
            },
            "worldspawn",
        ),
        edict(
            EntVars {
                modelindex: 1,
                solid: SOLID_BBOX,
                flags: FL_CLIENT,
                origin: [0.0; 3],
                size: [32.0, 32.0, 72.0],
                absmin: [-16.0, -16.0, -36.0],
                absmax: [16.0, 16.0, 36.0],
                velocity: [10.0, 0.0, 0.0],
                health: 100.0,
                ..Default::default()
            },
            "player",
        ),
        edict(
            EntVars {
                modelindex: 1,
                solid: SOLID_BBOX,
                flags: FL_CLIENT,
                origin: [50.0, 0.0, 0.0],
                size: [32.0, 32.0, 72.0],
                absmin: [34.0, -16.0, -36.0],
                absmax: [66.0, 16.0, 36.0],
                health: 100.0,
                ..Default::default()
            },
            "player",
        ),
    ];
    sv.clients[0].state = ClientState::Spawned;
    sv.clients[0].edict = 1;
    sv.clients[0].local_weapons = true;
    sv.clients[0].lag_compensation = true;
    sv.clients[0].name = "p0".into();
    sv.clients[1].state = ClientState::Spawned;
    sv.clients[1].edict = 2;
    sv.clients[1].local_weapons = true;
    sv.clients[1].lag_compensation = true;
    sv.clients[1].name = "p1".into();
    sv.pmove.player_mins[0] = [-16.0, -16.0, -36.0];
    sv.pmove.player_maxs[0] = [16.0, 16.0, 36.0];
    sv
}

#[test]
fn setup_finish_pmove_roundtrip() {
    let mut sv = two_player_engine();
    // SV_RunCmd кладёт ucmd.viewangles в v_angle ДО SV_SetupPMove
    sv.edicts[1].v.v_angle = [30.0, 45.0, 5.0];
    let ucmd = UserCmd {
        msec: 10,
        viewangles: [30.0, 45.0, 5.0],
        buttons: 1,
        ..Default::default()
    };
    let area = AreaNode::leaf(vec![2], vec![]);
    sv.setup_pmove(0, &ucmd, "physinfo!", &area);
    assert_eq!(sv.pmove.player_index, 0);
    assert!(sv.pmove.multiplayer);
    assert_eq!(sv.pmove.cmd.buttons, 1);
    assert_eq!(sv.pmove.numphysent, 2); // world + client1 (в радиусе 256)
    assert_eq!(sv.pmove.visents[1].player, 2);
    assert_eq!(sv.pmove.physinfo, "physinfo!");
    // PM подвигает origin и выставит onground=0 (world)
    sv.host.pm_move(&mut sv.pmove, true);
    sv.finish_pmove(0);
    let v = sv.edicts[1].v;
    assert!((v.origin[0] - 0.1).abs() < 1e-5, "origin {:?}", v.origin); // 10 * 0.01
    assert!(v.flags & FL_ONGROUND != 0);
    assert_eq!(sv.edicts[1].groundentity, Some(0));
    // angles: pitch = -(30/3), yaw/roll как есть
    assert_eq!(v.angles, [-10.0, 45.0, 5.0]);
    assert_eq!(v.v_angle, [30.0, 45.0, 5.0]);
    assert!(!sv.pmove.runfuncs);
    assert!(sv.host.events.contains(&"minmax".to_string()));
}

#[test]
fn moving_ground_momentum() {
    let mut sv = two_player_engine();
    sv.edicts[1].v.velocity = [0.0; 3];
    sv.edicts[1].v.basevelocity = [100.0, 0.0, 0.0];
    sv.check_moving_ground(1, 0.02);
    // 0 + (1 + 0.02*0.5)*100 = 101
    assert!((sv.edicts[1].v.velocity[0] - 101.0).abs() < 1e-4);
    assert_eq!(sv.edicts[1].v.basevelocity, [0.0; 3]);
    // с FL_BASEVELOCITY импульс не применяется повторно, флаг сбрасывается
    sv.edicts[1].v.basevelocity = [50.0, 0.0, 0.0];
    sv.edicts[1].v.flags |= FL_BASEVELOCITY;
    let before = sv.edicts[1].v.velocity;
    sv.check_moving_ground(1, 0.02);
    assert_eq!(sv.edicts[1].v.velocity, before);
    assert!(sv.edicts[1].v.flags & FL_BASEVELOCITY == 0);
}

#[test]
fn add_links_filters() {
    let mut sv = two_player_engine();
    // edict 3: trigger (пропускается до vis), edict 4: monsterclip BSP
    sv.edicts.push(edict(
        EntVars {
            modelindex: 1,
            solid: SOLID_TRIGGER,
            size: [10.0; 3],
            absmin: [-5.0; 3],
            absmax: [5.0; 3],
            ..Default::default()
        },
        "trigger",
    ));
    sv.edicts.push(edict(
        EntVars {
            modelindex: 1,
            solid: SOLID_BSP,
            flags: FL_MONSTERCLIP,
            size: [10.0; 3],
            absmin: [-5.0; 3],
            absmax: [5.0; 3],
            ..Default::default()
        },
        "clip",
    ));
    sv.pmove.player_index = 0;
    let area = AreaNode::leaf(vec![2, 3, 4], vec![]);
    sv.add_links_to_pmove(&area, [-256.0; 3], [256.0; 3]);
    // phys: только игрок1 (2). trigger — не vis и не phys. clip — vis, но не phys.
    assert_eq!(sv.pmove.numphysent, 1);
    assert_eq!(sv.pmove.numvisent, 2);
    assert_eq!(sv.pmove.physents[0].info, 2);
    assert_eq!(sv.pmove.visents[1].info, 4);
}

#[test]
fn ladders_collect_brush_water() {
    let mut sv = two_player_engine();
    sv.edicts.push(edict(
        EntVars {
            modelindex: 1,
            solid: SOLID_NOT,
            skin: CONTENTS_WATER,
            absmin: [-5.0; 3],
            absmax: [5.0; 3],
            ..Default::default()
        },
        "water",
    ));
    let area = AreaNode::leaf(vec![], vec![3]);
    sv.add_ladders_to_pmove(&area, [-256.0; 3], [256.0; 3]);
    assert_eq!(sv.pmove.nummoveent, 1);
    assert_eq!(sv.pmove.moveents[0].info, 3);
}

#[test]
fn should_unlag_gates() {
    let mut sv = two_player_engine();
    assert!(should_unlag_for_player(&sv.config, &sv.clients[0]));
    sv.config.unlag = 0;
    assert!(!should_unlag_for_player(&sv.config, &sv.clients[0]));
    sv.config.unlag = 1;
    sv.config.maxclients = 1;
    assert!(!should_unlag_for_player(&sv.config, &sv.clients[0]));
}

#[test]
fn unlag_setup_and_restore() {
    let mut sv = two_player_engine();
    sv.update_backup = 16;
    sv.clients[0].frames = vec![ClientFrame::default(); 16];
    sv.clients[0].outgoing_sequence = 5;
    sv.clients[0].latency = 0.1;
    sv.clients[0].lastcmd.lerp_msec = 0;
    sv.clients[0].cl_updaterate = 0.0;
    sv.realtime = 10.0;
    sv.num_client_entities = 1024;
    sv.packet_entities = vec![EntityState::default(); 1024];
    // frame idx4 (новейший из сканируемых): senttime 9.95, other at x=100
    sv.clients[0].frames[4] = ClientFrame {
        senttime: 9.95,
        num_entities: 1,
        first_entity: 10,
    };
    sv.packet_entities[10] = EntityState {
        number: 2,
        origin: [100.0, 0.0, 0.0],
        health: 100.0,
        effects: 0,
    };
    // frame idx3: senttime 9.85, other at x=0. finalpush=9.9 -> break здесь, frac=0.5
    sv.clients[0].frames[3] = ClientFrame {
        senttime: 9.85,
        num_entities: 1,
        first_entity: 20,
    };
    sv.packet_entities[20] = EntityState {
        number: 2,
        origin: [0.0, 0.0, 0.0],
        health: 100.0,
        effects: 0,
    };

    sv.setup_move_interpolant(0);
    assert!(sv.has_update);
    // other edict сдвинут в интерполированную позицию 0 + 0.5*(100-0)=50 (f32-арифметика finalpush)
    assert!(
        (sv.edicts[2].v.origin[0] - 50.0).abs() < 1e-2,
        "origin {:?}",
        sv.edicts[2].v.origin
    );
    assert!(sv.interp[1].moving);
    assert_eq!(sv.interp[1].oldpos, [50.0, 0.0, 0.0]); // oldpos = текущая до сдвига (50)

    // restore возвращает oldpos
    sv.restore_move_interpolant(0);
    assert!(
        (sv.edicts[2].v.origin[0] - 50.0).abs() < 1e-2,
        "origin {:?}",
        sv.edicts[2].v.origin
    );
}

#[test]
fn restore_quirk_first_call() {
    let mut sv = two_player_engine();
    assert!(!sv.has_update);
    sv.restore_move_interpolant(0);
    assert!(sv.has_update, "первый restore только взводит has_update");
    assert_eq!(sv.edicts[2].v.origin, [50.0, 0.0, 0.0]);
}

#[test]
fn run_cmd_split_and_touch() {
    let mut sv = two_player_engine();
    // fakeclient, чтобы не дёргать interp в этом тесте
    sv.clients[0].fakeclient = true;
    let area = AreaNode::leaf(vec![2], vec![]);
    let ucmd = UserCmd {
        msec: 100, // >50 -> две половины по 50, вторая с impulse=0
        impulse: 7,
        viewangles: [0.0, 90.0, 0.0],
        ..Default::default()
    };
    sv.run_cmd_area(0, &ucmd, 42, &area);
    assert_eq!(sv.host.pm_moves, 2);
    // origin подвигался дважды по 0.05*10=0.5 -> суммарно 1.0 (velocity=10)
    assert!(
        (sv.edicts[1].v.origin[0] - 1.0).abs() < 1e-4,
        "origin {:?}",
        sv.edicts[1].v.origin
    );
    // impusle дошёл только с первой половины
    assert_eq!(sv.edicts[1].v.impulse, 7);
    // velocity после touch-цикла восстановлен
    assert_eq!(sv.edicts[1].v.velocity, [10.0, 0.0, 0.0]);
    // impact по physent 1 (edict 2), последовательность хоста соблюдена
    assert_eq!(sv.host.impacts.len(), 2);
    assert_eq!(sv.host.impacts[0].0, 2);
    let ev = &sv.host.events;
    let pos = |s: &str| ev.iter().position(|e| e == s).unwrap();
    assert!(pos("cmd_start") < pos("pre"));
    assert!(pos("post") < ev.len());

    // impulse 204 -> refresh_userinfo
    let mut sv2 = two_player_engine();
    sv2.clients[0].fakeclient = true;
    let u2 = UserCmd {
        msec: 10,
        impulse: 204,
        ..Default::default()
    };
    sv2.run_cmd_area(0, &u2, 1, &AreaNode::leaf(vec![], vec![]));
    assert!(sv2.host.events.contains(&"refresh".to_string()));
}

#[test]
fn run_cmd_deferred_when_next_movetime_future() {
    let mut sv = two_player_engine();
    sv.realtime = 5.0;
    sv.clients[0].next_movetime = 6.0;
    let u = UserCmd {
        msec: 10,
        ..Default::default()
    };
    sv.run_cmd(0, &u, 0);
    assert_eq!(sv.host.pm_moves, 0);
    assert!((sv.clients[0].last_movetime - 0.01).abs() < 1e-9);
}

#[test]
fn play_sound_and_event_flags() {
    let mut sv = two_player_engine();
    sv.pmove.player_index = 0;
    sv.pfn_play_sound(1, "x.wav", 1.0, 1.0, 0, 100);
    assert_eq!(sv.host.sounds, vec![(1, true)]); // local_weapons -> exclude=true

    sv.host.dedicated = true;
    sv.pfn_playback_event_full(0, 1, 9, 0.0, [0.0; 3], [0.0; 3], 0.0, 0.0, 0, 0, 0, 0);
    assert!(
        sv.host.events.iter().any(|e| e == "event2:1"),
        "{:?}",
        sv.host.events
    );
}

#[test]
fn init_client_move_hulls() {
    let mut sv = engine(2);
    sv.init_client_move();
    assert!(sv.pmove.server);
    assert!(!sv.pmove.runfuncs);
    // hull0 перезаписан dll get_hull_bounds
    assert_eq!(sv.pmove.player_mins[0], [-32.0; 3]);
    assert_eq!(sv.pmove.player_mins[1], [-16.0, -16.0, -18.0]);
    assert!(sv.host.events.contains(&"pm_init".to_string()));
}

#[test]
fn find_ent_in_pack_wraps() {
    let pack: Vec<EntityState> = (0..8)
        .map(|i| EntityState {
            number: i,
            ..Default::default()
        })
        .collect();
    // first_entity=6, num=4 -> слоты 6,7,0,1 ; number 1 на третьей итерации
    let frame = ClientFrame {
        senttime: 0.0,
        num_entities: 4,
        first_entity: 6,
    };
    let found = find_ent_in_pack(&pack, 8, 1, &frame).unwrap();
    assert_eq!(found.number, 1);
    assert!(find_ent_in_pack(&pack, 8, 99, &frame).is_none());
}

// ---- нейтральные дефолты трейтов (REALIZATION): пустой мир/хост не паникуют ----
struct NoopWorld;
impl PmoveWorld for NoopWorld {}
struct NoopHost;
impl PmoveHost for NoopHost {}

#[test]
fn trait_defaults_no_hit() {
    let w = NoopWorld;
    assert!(w.model_info(1).is_none());
    assert_eq!(w.true_point_contents([0.0; 3]), CONTENTS_EMPTY);
    assert_eq!(w.hull_point_contents(0, 0, [1.0; 3]), CONTENTS_EMPTY);
    assert_eq!(w.get_model_type(1), 0);
    assert_eq!(w.get_model_bounds(1), ([0.0; 3], [0.0; 3]));

    let pm = PlayerMove::default();
    let tr = w.player_trace_ext(&pm, [0.0; 3], [10.0, 0.0, 0.0], 0, &[], -1, None);
    assert_eq!(tr.fraction, 1.0);
    assert_eq!(tr.endpos, [10.0, 0.0, 0.0]);
    assert_eq!(tr.ent, -1);
    assert!(!tr.allsolid && !tr.startsolid);

    let (idx, tp) = w.test_player_position(&pm, [1.0, 2.0, 3.0], None);
    assert_eq!(idx, -1);
    assert_eq!(tp.fraction, 1.0);
    assert_eq!(tp.endpos, [1.0, 2.0, 3.0]);

    let pe = PhysEnt {
        origin: [5.0, 0.0, 0.0],
        ..Default::default()
    };
    assert_eq!(w.hull_for_bsp(&pe, 2), (0, [5.0, 0.0, 0.0]));
    let rh = w.recursive_hull_check(0, [0.0; 3], [7.0, 0.0, 0.0]);
    assert_eq!(rh.fraction, 1.0);
    assert_eq!(rh.endpos, [7.0, 0.0, 0.0]);
    assert!(rh.ent.is_none());
    assert!(w.trace_texture(&pe, [0.0; 3], [1.0; 3]).is_none());
    assert!(w.trace_surface(&pe, [0.0; 3], [1.0; 3]).is_none());
    assert!(w
        .clip_pmove_to_entity(&pe, [0.0; 3], [0.0; 3], [0.0; 3], [1.0; 3])
        .is_none());
}

#[test]
fn host_defaults_noop() {
    let mut h = NoopHost;
    assert!(!h.allow_lag_compensation());
    assert!(!h.is_dedicated());
    assert!(!h.sv_update_player_base_velocity(0));
    assert!(h.get_hull_bounds(0).is_none());

    let mut mins = [[9.0; 3]; MAX_MAP_HULLS];
    let mut maxs = [[8.0; 3]; MAX_MAP_HULLS];
    h.setup_hulls(&mut mins, &mut maxs);
    assert_eq!(mins[0], [9.0; 3]);
    assert_eq!(maxs[0], [8.0; 3]);

    let mut pm = PlayerMove {
        origin: [1.0, 2.0, 3.0],
        ..Default::default()
    };
    h.pm_init(&mut pm);
    h.pm_move(&mut pm, true);
    assert_eq!(pm.origin, [1.0, 2.0, 3.0]); // no-op: физика не тронута
                                            // остальные колбэки тоже просто не паникуют
    h.cmd_start(0, &UserCmd::default(), 0);
    h.cmd_end(0);
    h.player_pre_think(0);
    h.player_post_think(0);
    h.player_run_think(0, 0.01, 1.0);
    h.update_base_velocity(0);
    h.link_edict(0, true);
    h.impact(0, 0, &Trace::default());
    h.set_min_max_size(0, [0.0; 3], [1.0; 3]);
    h.start_sound_ex(0, 0, "x.wav", 1.0, 1.0, 0, 100, false);
    h.playback_event_full(0, 0, 1, 0.0, [0.0; 3], [0.0; 3], 0.0, 0.0, 0, 0, 0, 0);
    h.refresh_userinfo();
    h.particle([0.0; 3], 0, 1.0, 0, 0);
    h.cvar_set_float("x", 1.0);
}

#[test]
fn sv_pmove_with_noop_world_and_host() {
    let mut sv = SvPmove::new(NoopWorld, NoopHost, 1);
    sv.init_client_move(); // setup_hulls/pm_init no-op, hulls остаются нулевыми
    assert!(sv.pmove.server);
    assert_eq!(sv.pmove.player_mins[0], [0.0; 3]);

    let tr = sv.pfn_player_trace([0.0; 3], [10.0, 0.0, 0.0], 0, -1, None);
    assert_eq!((tr.fraction, tr.endpos), (1.0, [10.0, 0.0, 0.0]));

    let (idx, tp) = sv.pfn_test_player_position([1.0; 3], None);
    assert_eq!(idx, -1);
    assert_eq!(tp.endpos, [1.0; 3]);

    assert_eq!(
        sv.pfn_point_contents([0.0; 3]),
        (CONTENTS_EMPTY, CONTENTS_EMPTY)
    );

    let pe = PhysEnt {
        solid: SOLID_BSP,
        origin: [10.0, 0.0, 0.0],
        ..Default::default()
    };
    let (frac, tm) = sv.pfn_trace_model(&pe, [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]);
    assert_eq!(frac, 1.0);
    assert_eq!(tm.endpos, [20.0, 0.0, 0.0]);
    assert!(tm.ent.is_none());
}

// ---- PM RUN: реальный шаг (PlayerStepHost поверх FlatPmWorld, пол z=0) ----

#[test]
fn pm_run_forward_gravity_lands_flat_floor() {
    let mut host = PlayerStepHost::new(0.0);
    // старт: центр халла z=156 над полом 0, forwardmove вперёд (yaw 0 -> +X)
    let mut pm = PlayerMove {
        origin: [0.0, 0.0, 156.0],
        onground: -1,
        cmd: UserCmd {
            msec: 16,
            forwardmove: 320.0,
            viewangles: [0.0, 0.0, 0.0],
            ..Default::default()
        },
        ..Default::default()
    };
    let mut landed = false;
    for _ in 0..200 {
        host.pm_move(&mut pm, true);
        if pm.onground >= 0 {
            landed = true;
            break;
        }
    }
    assert!(
        landed,
        "гравитация должна посадить на пол, origin={:?}",
        pm.origin
    );
    // центр халла на полу: floor(0) - player_mins.z(-36) = 36
    assert!(
        (pm.origin[2] - 36.0).abs() < 0.75,
        "origin z={}",
        pm.origin[2]
    );
    assert_eq!(pm.velocity[2], 0.0);
    assert_eq!(pm.onground, 0); // мировая physent[0]
    assert!(pm.flags & FL_ONGROUND != 0);
    // дальше на земле: accelerate вперёд, движение +X в пределах maxspeed
    for _ in 0..30 {
        host.pm_move(&mut pm, true);
        assert!(pm.onground >= 0);
    }
    assert!(
        pm.origin[0] > 5.0,
        "forwardmove должен двигать +X, x={}",
        pm.origin[0]
    );
    let speed = (pm.velocity[0] * pm.velocity[0] + pm.velocity[1] * pm.velocity[1]).sqrt();
    assert!(
        speed > 100.0 && speed <= PLAYER_MAXSPEED + 1.0,
        "speed={speed}"
    );
    assert!(
        (pm.origin[2] - 36.0).abs() < 0.75,
        "origin z={}",
        pm.origin[2]
    );
    // отпускаем ввод — трение гасит XY
    pm.cmd.forwardmove = 0.0;
    for _ in 0..120 {
        host.pm_move(&mut pm, true);
    }
    let speed2 = (pm.velocity[0] * pm.velocity[0] + pm.velocity[1] * pm.velocity[1]).sqrt();
    assert!(speed2 < 1.0, "после трения speed={speed2}");
}

#[test]
fn pm_run_jump_from_ground_flat_floor() {
    let mut host = PlayerStepHost::new(0.0);
    // стоим на полу 0 (центр hull1 z=36), прыжок с земли
    let mut pm = PlayerMove {
        origin: [0.0, 0.0, 36.0],
        onground: 0,
        flags: FL_ONGROUND,
        cmd: UserCmd {
            msec: 16,
            buttons: IN_JUMP,
            ..Default::default()
        },
        ..Default::default()
    };
    host.pm_move(&mut pm, true);
    assert!(pm.velocity[2] > 200.0, "vz={}", pm.velocity[2]);
    assert!(pm.origin[2] > 36.0, "origin z={}", pm.origin[2]);
    assert_eq!(pm.onground, -1);
    assert!(pm.flags & FL_ONGROUND == 0);
    // в воздухе кнопка прыжка vz не переустанавливает (только гравитация)
    pm.cmd.buttons = IN_JUMP;
    host.pm_move(&mut pm, true);
    assert!(
        pm.velocity[2] < PLAYER_JUMP_VELOCITY,
        "vz={}",
        pm.velocity[2]
    );
    // отпускаем и падаем обратно на пол
    pm.cmd.buttons = 0;
    let mut landed = false;
    for _ in 0..200 {
        host.pm_move(&mut pm, true);
        if pm.onground >= 0 {
            landed = true;
            break;
        }
    }
    assert!(landed, "должен приземлиться, origin={:?}", pm.origin);
    assert!(
        (pm.origin[2] - 36.0).abs() < 0.75,
        "origin z={}",
        pm.origin[2]
    );
    assert_eq!(pm.velocity[2], 0.0);
}

#[test]
fn sv_run_cmd_flat_floor_forward_and_land() {
    // Полный путь: SvPmove::run_cmd_area -> setup -> pm_move_with_world
    // (PlayerStepHost) -> finish. Мир и хост — один плоский пол z=0.
    let mut sv = SvPmove::new(FlatPmWorld::new(0.0), PlayerStepHost::new(0.0), 1);
    sv.edicts = vec![
        edict(
            EntVars {
                modelindex: 1,
                solid: SOLID_BSP,
                ..Default::default()
            },
            "worldspawn",
        ),
        edict(
            EntVars {
                origin: [0.0, 0.0, 36.0],
                health: 100.0,
                ..Default::default()
            },
            "player",
        ),
    ];
    sv.clients[0].state = ClientState::Spawned;
    sv.clients[0].edict = 1;
    sv.clients[0].fakeclient = true; // без interp-веток
    let area = AreaNode::leaf(vec![], vec![]);
    let ucmd = UserCmd {
        msec: 16,
        forwardmove: 320.0,
        viewangles: [0.0, 0.0, 0.0],
        ..Default::default()
    };
    for _ in 0..30 {
        sv.run_cmd_area(0, &ucmd, 1, &area);
    }
    let v = sv.edicts[1].v;
    assert!(
        v.origin[0] > 5.0,
        "forwardmove через run_cmd: origin={:?}",
        v.origin
    );
    assert!(
        (v.origin[2] - 36.0).abs() < 0.75,
        "origin z={}",
        v.origin[2]
    );
    assert!(v.flags & FL_ONGROUND != 0, "flags={}", v.flags);
    assert_eq!(sv.edicts[1].groundentity, Some(0));
    assert_eq!(v.velocity[2], 0.0);
}
